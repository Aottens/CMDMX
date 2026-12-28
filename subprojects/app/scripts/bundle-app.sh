#!/usr/bin/env bash
# Wrap the SwiftPM binary into a minimal .app bundle. No Xcode needed.
# Usage: scripts/bundle-app.sh [debug|release] [version] [build]   (default: release 0.0.0 dev, REL-03)
# UNIVERSAL=1 builds arm64 + x86_64 (make-dmg.sh sets it).
# Else cmdmx-mcp is built and bundled too (AST-01); with UNIVERSAL=1 make-dmg.sh adds it.
# VIZ=1 also builds cmdmx-viz and bundles it as Contents/Helpers/CMDMXVIZ.app (REL-32, make-dmg.sh sets it).
set -euo pipefail
cd "$(dirname "$0")/.."
CONFIG="${1:-release}" VERSION="${2:-0.0.0}" BUILD="${3:-dev}"
MCP_BIN=
if [ "${UNIVERSAL:-}" != 1 ]; then
  # Before local-sdk.sh: its SDKROOT is for Swift only.
  if [ "$CONFIG" = release ]; then
    (cd ../engine && cargo build --release -p cmdmx-mcp)
  else
    (cd ../engine && cargo build -p cmdmx-mcp)
  fi
  MCP_BIN="$(cd ../engine && cd "${CARGO_TARGET_DIR:-target}" && pwd)/$CONFIG/cmdmx-mcp"
fi
. scripts/local-sdk.sh
if [ "${UNIVERSAL:-}" = 1 ]; then
  # One arch per build, then lipo: a two-arch `swift build` needs Xcode's xcbuild (not in the CLT).
  # Swift 6.4 shares one bin folder between arches (5.10 has one each), so copy each arch's binaries aside (REL-07).
  for a in arm64 x86_64; do
    swift build -c "$CONFIG" --arch "$a"
    P="$(swift build -c "$CONFIG" --arch "$a" --show-bin-path)"
    cp "$P/CMDMX" ".build/CMDMX-$a"
    cp "$P/cmdmx-media" ".build/cmdmx-media-$a"
  done
  BIN=".build/CMDMX-universal"
  lipo -create -output "$BIN" .build/CMDMX-arm64 .build/CMDMX-x86_64
  MEDIA_BIN=".build/cmdmx-media-universal"
  lipo -create -output "$MEDIA_BIN" .build/cmdmx-media-arm64 .build/cmdmx-media-x86_64
else
  swift build -c "$CONFIG"
  BIN="$(swift build -c "$CONFIG" --show-bin-path)/CMDMX"
  MEDIA_BIN="$(swift build -c "$CONFIG" --show-bin-path)/cmdmx-media"
fi
VIZAPP=
if [ "${VIZ:-}" = 1 ]; then
  VZ=../visualiser
  if [ "${UNIVERSAL:-}" = 1 ]; then
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
      (cd "$VZ" && cargo build --release -p cmdmx-viz --target "$t")
    done
    VIZ_BIN=".build/cmdmx-viz-universal"
    lipo -create -output "$VIZ_BIN" "$VZ/target/aarch64-apple-darwin/release/cmdmx-viz" "$VZ/target/x86_64-apple-darwin/release/cmdmx-viz"
  else
    (cd "$VZ" && cargo build --release -p cmdmx-viz)
    VIZ_BIN="$VZ/target/release/cmdmx-viz"
  fi
  VIZAPP="$PWD/.build/CMDMX.app/Contents/Helpers/CMDMXVIZ.app"
fi
APP=".build/CMDMX.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/CMDMX"
cp "$MEDIA_BIN" "$APP/Contents/MacOS/cmdmx-media"
[ -z "$MCP_BIN" ] || cp "$MCP_BIN" "$APP/Contents/MacOS/cmdmx-mcp"
cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>CMDMX</string>
  <key>CFBundleDisplayName</key><string>CMDMX</string>
  <key>CFBundleIdentifier</key><string>nl.colourmotion.dmx</string>
  <key>CFBundleExecutable</key><string>CMDMX</string>
  <key>NSHumanReadableCopyright</key><string>© 2026 Colourmotion</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSLocalNetworkUsageDescription</key><string>CMDMX uses the local network to send DMX over the network, to receive NDI pictures and to operate another Mac's console.</string>
  <key>NSBonjourServices</key><array><string>_cmdmx._tcp</string></array>
  <key>NSAppTransportSecurity</key><dict><key>NSAllowsLocalNetworking</key><true/></dict>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
</dict></plist>
PLIST
cp ../website/brand/cmdmx.icns "$APP/Contents/Resources/AppIcon.icns"
if [ -n "$VIZAPP" ]; then
  mkdir -p "$VIZAPP/Contents/MacOS" "$VIZAPP/Contents/Resources"
  cp ../website/brand/cmdmxviz.icns "$VIZAPP/Contents/Resources/AppIcon.icns"
  cp "$VIZ_BIN" "$VIZAPP/Contents/MacOS/cmdmx-viz"
  cat > "$VIZAPP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>CMDMXVIZ</string>
  <key>CFBundleDisplayName</key><string>CMDMXVIZ</string>
  <key>CFBundleIdentifier</key><string>nl.colourmotion.dmx.viz</string>
  <key>CFBundleExecutable</key><string>cmdmx-viz</string>
  <key>CFBundleIconFile</key><string>AppIcon</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$VERSION</string>
  <key>CFBundleVersion</key><string>$BUILD</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSLocalNetworkUsageDescription</key><string>CMDMXVIZ receives Art-Net and sACN from your network.</string>
</dict></plist>
PLIST
fi
# Ad-hoc signature so Gatekeeper lets it run locally.
codesign --force --sign - "$APP/Contents/MacOS/cmdmx-media" >/dev/null 2>&1 || true
[ -z "$MCP_BIN" ] || { codesign --force --sign - "$APP/Contents/MacOS/cmdmx-mcp" >/dev/null 2>&1 || true; }
# REL-33: the helper app before the outer app.
[ -n "$VIZAPP" ] && { codesign --force --sign - "$VIZAPP" >/dev/null 2>&1 || true; }
codesign --force --sign - "$APP" >/dev/null 2>&1 || true
echo "Built $APP"
