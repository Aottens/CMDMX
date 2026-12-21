#!/usr/bin/env bash
# Copy the brand masters from the brand repo and render the PNGs (BRD-21, 23). macOS only.
# Usage: make-images.sh <path to a checkout of github.com/Aottens/colourmotion>
set -euo pipefail
[ $# = 1 ] && [ -d "$1/masters" ] || { echo "usage: $0 <colourmotion checkout>" >&2; exit 1; }
M="$1/masters"
cd "$(dirname "$0")"
for pair in favicon.svg:cmdmx-16.svg lockup.svg:lockup-cmdmx.svg lockup-dark.svg:lockup-cmdmx-paper.svg \
  cmdmx.icns:cmdmx.icns cmdmxviz.icns:cmdmxviz.icns; do
  cp "$M/${pair#*:}" "${pair%%:*}"
done
render() { swift render.swift "$@"; }
render "$M/cmdmx.svg" favicon-32.png 32 32
render "$M/cmdmx-icon.svg" apple-touch-icon.png 180 180
# og/social: paper background, lockup centred at 60% of the width.
T="$(mktemp -d)"; trap 'rm -rf "$T"' EXIT
for spec in og-image:1200:630 social-preview:1280:640; do
  IFS=: read -r name w h <<<"$spec"
  python3 - "$M/lockup-cmdmx.svg" "$w" "$h" >"$T/$name.svg" <<'PY'
import re, sys
src, w, h = open(sys.argv[1]).read(), int(sys.argv[2]), int(sys.argv[3])
vx, vy, vw, vh = map(float, re.search(r'viewBox="([^"]+)"', src).group(1).split())
inner = re.search(r'<svg[^>]*>(.*)</svg>', src, re.S).group(1)
s = 0.6 * w / vw
print(f'<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">'
      f'<rect width="{w}" height="{h}" fill="#f1f0ea"/>'
      f'<g transform="translate({(w - vw * s) / 2:.3f} {(h - vh * s) / 2:.3f}) scale({s:.5f}) translate({-vx} {-vy})">{inner}</g></svg>')
PY
  render "$T/$name.svg" "$name.png" "$w" "$h"
done
echo "brand repo commit: $(git -C "$1" rev-parse --short HEAD)"
