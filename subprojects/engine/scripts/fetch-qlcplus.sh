#!/usr/bin/env bash
# Fetch the QLC+ fixture library and the gobo pictures the fixtures name, at a pinned commit,
# into vendor/qlcplus (LIB-13, LIB-46).
# The files are Apache-2.0 (QLC+ project); the licence and notice are copied alongside.
# The set is built in a temp dir and replaces vendor/qlcplus only when whole.
# Usage: scripts/fetch-qlcplus.sh            (re-run to refresh; never needed at runtime)
set -euo pipefail
cd "$(dirname "$0")/.."
COMMIT=3d832cec0042ad937d0da0346e7b953f5952cec7
DEST=vendor/qlcplus
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
curl -sfL "https://codeload.github.com/mcallegari/qlcplus/tar.gz/$COMMIT" -o "$TMP/qlcplus.tar.gz"
mkdir "$TMP/x"
tar -xzf "$TMP/qlcplus.tar.gz" -C "$TMP/x" --strip-components=1 \
  "qlcplus-$COMMIT/resources/fixtures" "qlcplus-$COMMIT/resources/gobos" "qlcplus-$COMMIT/COPYING"
NEW="$TMP/new"
mkdir -p "$NEW/gobos"
cp -R "$TMP/x/resources/fixtures/." "$NEW/fixtures/"
# LIB-46: the pictures the fixtures name (Res1 ending .svg or .png), sorted unique.
find "$NEW/fixtures" -name '*.qxf' -exec cat {} + \
  | grep -oiE 'Res1="[^"]*\.(svg|png)"' | sed -e 's/^Res1="//' -e 's/"$//' | LC_ALL=C sort -u > "$TMP/pictures"
while IFS= read -r pic; do
  [ -f "$TMP/x/resources/gobos/$pic" ] || { echo "fetch-qlcplus: gobo picture '$pic' is named by a fixture but missing in resources/gobos" >&2; exit 1; }
  mkdir -p "$NEW/gobos/$(dirname "$pic")"
  cp "$TMP/x/resources/gobos/$pic" "$NEW/gobos/$pic"
done < "$TMP/pictures"
cp "$TMP/x/COPYING" "$NEW/LICENSE"
cat > "$NEW/NOTICE" <<NOTICE
Fixture definitions (resources/fixtures) and gobo pictures (resources/gobos) from
Q Light Controller Plus (https://github.com/mcallegari/qlcplus),
commit $COMMIT, licensed under the Apache License 2.0 (see LICENSE).
Authors are named in each fixture file's <Creator> element.
NOTICE
echo "$COMMIT" > "$NEW/COMMIT"
rm -rf "$DEST"
mkdir -p "$(dirname "$DEST")"
mv "$NEW" "$DEST"
BYTES=$(find "$DEST/gobos" -type f -exec cat {} + | wc -c | tr -d ' ')
echo "QLC+ fixtures at $COMMIT: $(find "$DEST/fixtures" -name '*.qxf' | wc -l | tr -d ' ') files, $(find "$DEST/gobos" -type f | wc -l | tr -d ' ') gobo pictures ($BYTES bytes) in $DEST"
