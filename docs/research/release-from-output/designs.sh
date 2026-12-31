#!/bin/sh
# ./designs.sh 1500: the eight kinds of shows of docs/research/letting-go-simple.md, 1500 seeds each with and without effects, on the
# engine this folder is linked to and on the simple design. NO_BAR=1 leaves the cells of the bar with one dimmer out; WHERE=1 prints examples.
cd "$(dirname "$0")" || exit 1
: "${CARGO_TARGET_DIR:?set a target directory of your own}"
cargo build --release --quiet || exit 1
B="$CARGO_TARGET_DIR/release/release-from-output"
O=$(mktemp -d)
K="designs designs-hand designs-rich designs-rich-hand designs-rich-faders designs-rich-hand-faders designs-hand-blind designs-rich-hand-faders-blind"
for k in $K; do "$B" "$k" "${1:-300}" > "$O/$k" 2>&1 & done
wait
for k in $K; do cat "$O/$k"; done
