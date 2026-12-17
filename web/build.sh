#!/usr/bin/env bash
# Builds Blitfin for a browser into target/web: static files, for any web server to hand out
# (docs/web.md). usage: web/build.sh [dev]    dev: not optimized, and much quicker to build
# With BLITFIN_WEB_BUDGET=<bytes> it fails where the page, gzipped, is bigger than that.
# Needs: the wasm32-unknown-unknown target (`rustup target add`), wasm-bindgen-cli of the
# version Cargo.lock has for wasm-bindgen, and `npm install` done in web/, for hls.js.
set -euo pipefail
cd "$(dirname "$0")/.."

profile="${1:-web}"
cargo build -p blitfin --target wasm32-unknown-unknown --profile "$profile"
built="target/wasm32-unknown-unknown/$([ "$profile" = dev ] && echo debug || echo "$profile")"

out=target/web
rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-dir "$out" "$built/blitfin.wasm"
cp web/index.html web/node_modules/hls.js/dist/hls.min.js "$out/"
# The icon (docs/decisions/0059): not counted below, the page runs without it.
cp tools/package/icons/blitfin.svg "$out/icon.svg"
cp tools/package/icons/blitfin.png "$out/icon.png"

size() { wc -c < "$1" | tr -d ' '; }
zipped() { gzip -9 -c "$1" | wc -c | tr -d ' '; }
total=0
for file in blitfin_bg.wasm blitfin.js hls.min.js index.html; do
  printf '%s: %s bytes, %s gzipped\n' "$file" "$(size "$out/$file")" "$(zipped "$out/$file")"
  total=$((total + $(zipped "$out/$file")))
done
printf 'the page in all: %s bytes gzipped\n' "$total"
if [ "$total" -gt "${BLITFIN_WEB_BUDGET:-$total}" ]; then
  printf 'that is more than the %s allowed\n' "$BLITFIN_WEB_BUDGET"
  exit 1
fi
