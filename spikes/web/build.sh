#!/usr/bin/env bash
# Builds the web spike into spikes/web/dist (static files). usage: build.sh [release|dev]
# Needs: wasm32-unknown-unknown target, wasm-bindgen-cli 0.2.129, `npm install` done here.
set -euo pipefail
cd "$(dirname "$0")"
[ -d .zed ] || ./prepare-gpui.sh

profile="${1:-release}"
cargo build --target wasm32-unknown-unknown --profile "$profile" --bins
out="target/wasm32-unknown-unknown/$([ "$profile" = dev ] && echo debug || echo "$profile")"

rm -rf dist
mkdir -p dist/vendor
for bin in player input transparent; do
  wasm-bindgen --target web --no-typescript --out-dir dist "$out/$bin.wasm"
done
cp index.html input.html transparent.html dist/
cp node_modules/hls.js/dist/hls.min.js dist/vendor/

for bin in player input transparent; do
  printf '%s_bg.wasm: %s bytes, %s gzipped\n' "$bin" \
    "$(wc -c < "dist/${bin}_bg.wasm" | tr -d ' ')" "$(gzip -9 -c "dist/${bin}_bg.wasm" | wc -c | tr -d ' ')"
done
