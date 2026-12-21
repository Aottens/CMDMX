#!/usr/bin/env bash
# BRD-21..25, 27: the brand files taken from the brand repo (Aottens/colourmotion), and where they are used.
# With COLOURMOTION_DIR set to a checkout of the brand repo it also checks the copies equal its masters.
# Usage: scripts/check-brand-assets.sh   (from anywhere in the repo; CI runs it in the engine job)
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
B=subprojects/website/brand
fail=0
no() { echo "FAIL: $*"; fail=1; }

# BRD-21: the copies, the script that makes them, the README.
for f in favicon.svg lockup.svg lockup-dark.svg cmdmx.icns cmdmxviz.icns favicon-32.png apple-touch-icon.png \
  og-image.png social-preview.png README.md; do
  [ -s "$B/$f" ] || no "BRD-21: $B/$f missing"
done
[ -x "$B/make-images.sh" ] || no "BRD-21: $B/make-images.sh missing or not executable"
for f in "$B"/*.svg; do
  grep -qiE '<image|<text|placeholder' "$f" && no "BRD-21: $f has a raster, text or a placeholder"
done
grep -qi placeholder "$B/README.md" 2>/dev/null && no "BRD-21: $B/README.md still says placeholder"
for w in 'Aottens/colourmotion' 'Schibsted Grotesk' 'OFL' ':1' 'clear space' 'minimum'; do
  grep -qiF "$w" "$B/README.md" 2>/dev/null || no "BRD-21: $B/README.md does not mention '$w'"
done
grep -qE '\b[0-9a-f]{7,40}\b' "$B/README.md" 2>/dev/null || no "BRD-21: $B/README.md names no brand repo commit"
if [ -n "${COLOURMOTION_DIR:-}" ]; then
  M="$COLOURMOTION_DIR/masters"
  for pair in favicon.svg:cmdmx-16.svg lockup.svg:lockup-cmdmx.svg lockup-dark.svg:lockup-cmdmx-paper.svg \
    cmdmx.icns:cmdmx.icns cmdmxviz.icns:cmdmxviz.icns; do
    cmp -s "$B/${pair%%:*}" "$M/${pair#*:}" || no "BRD-21: $B/${pair%%:*} is not the master ${pair#*:}"
  done
fi

# BRD-22, 27: the icons are real .icns files and the bundle script puts each in its bundle.
for f in cmdmx.icns cmdmxviz.icns; do
  [ "$(head -c 4 "$B/$f" 2>/dev/null)" = icns ] || no "BRD-22/27: $B/$f is not an .icns"
done
S=subprojects/app/scripts/bundle-app.sh
[ "$(grep -c '<key>CFBundleIconFile</key><string>AppIcon</string>' "$S")" = 2 ] \
  || no "BRD-22/27: $S does not set CFBundleIconFile AppIcon in both Info.plists"
grep -qE 'brand/cmdmx\.icns.*Contents/Resources/AppIcon\.icns' "$S" || no "BRD-22: $S does not copy cmdmx.icns"
grep -qE 'brand/cmdmxviz\.icns.*Contents/Resources/AppIcon\.icns' "$S" || no "BRD-27: $S does not copy cmdmxviz.icns"
D=subprojects/app/scripts/check-dmg.sh
grep -q 'BRD-22' "$D" || no "BRD-22: $D does not check the app icon"
grep -q 'BRD-27' "$D" || no "BRD-27: $D does not check CMDMXVIZ's icon"

# BRD-23: sizes, and the landing page uses them.
size() { file "$B/$1" 2>/dev/null | grep -qF "PNG image data, $2," || no "BRD-23: $B/$1 is not a $2 PNG"; }
size favicon-32.png '32 x 32'
size apple-touch-icon.png '180 x 180'
size og-image.png '1200 x 630'
size social-preview.png '1280 x 640'
I=subprojects/website/index.html
grep -qE '<link rel="icon"[^>]*href="brand/favicon-32\.png"' "$I" || no "BRD-23: $I does not link favicon-32.png"
grep -qE '<link rel="apple-touch-icon"[^>]*href="brand/apple-touch-icon\.png"' "$I" || no "BRD-23: $I does not link apple-touch-icon.png"
grep -qE '<meta property="og:image" content="https://[^"]*/brand/og-image\.png"' "$I" || no "BRD-23: $I has no og:image"

# BRD-24: the README opens with the lockup, dark and light.
head -8 README.md | grep -qF '<picture>' || no "BRD-24: README.md does not open with a <picture>"
head -8 README.md | grep -qE 'media="\(prefers-color-scheme: dark\)" srcset="subprojects/website/brand/lockup-dark\.svg"' \
  || no "BRD-24: README.md has no dark lockup source"
head -8 README.md | grep -qE '<img src="subprojects/website/brand/lockup\.svg" alt="CMDMX by Colourmotion"' \
  || no "BRD-24: README.md has no lockup image"

# BRD-25: no Avolites or Titan in the brand files, and only the brand's colours
# (L115 #039773, L132 #0287d1, ink #0e0e10, paper #f1f0ea, dark ground #24282b).
grep -liE 'avolites|titan' "$B"/*.svg && no "BRD-25: a brand file names Avolites or Titan (above)"
bad=$(grep -ohiE '#[0-9a-f]{6}\b' "$B"/*.svg | tr 'A-F' 'a-f' | sort -u | grep -vxE '#(039773|0287d1|0e0e10|f1f0ea|24282b)')
[ -z "$bad" ] || no "BRD-25: colours outside the brand in $B/*.svg: $(echo $bad)"

[ $fail = 0 ] && echo "check-brand-assets: ok"
exit $fail
