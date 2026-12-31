#!/bin/sh
# ./run.sh 600: the four kinds of shows, 600 seeds each with and without effects, side by side.
cd "$(dirname "$0")" || exit 1
: "${CARGO_TARGET_DIR:?set a target directory of your own}"
cargo build --release --quiet || exit 1
B="$CARGO_TARGET_DIR/release/release-from-output"
O=$(mktemp -d)
for k in looks hand rich rich-hand; do "$B" "$k" "${1:-300}" > "$O/$k" 2>&1 & done
wait
cat "$O/looks" "$O/hand" "$O/rich" "$O/rich-hand"
