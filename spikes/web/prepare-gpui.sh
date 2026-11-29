#!/usr/bin/env bash
# Creates spikes/web/.zed: the crates of the pinned zed rev with gpui-web-transparent.patch applied.
#
# The web spike needs a patched gpui_web, and every GPUI crate has to come from one source tree,
# so it uses path dependencies into this copy instead of the git dependency the native spikes use.
#
# ZED_SRC: a zed checkout at the pinned rev. Defaults to cargo's own checkout, which exists once
# the native spikes were fetched (`cargo fetch --manifest-path spikes/Cargo.toml`).
set -euo pipefail
cd "$(dirname "$0")"
REV=1ee5d07
SRC="${ZED_SRC:-$(ls -d "$HOME"/.cargo/git/checkouts/zed-*/"$REV" 2>/dev/null | head -1)}"
[ -f "$SRC/Cargo.toml" ] || { echo "no zed checkout at rev $REV; set ZED_SRC" >&2; exit 1; }

rm -rf .zed
mkdir -p .zed/assets/fonts
cp "$SRC/Cargo.toml" .zed/
cp -R "$SRC/crates" .zed/crates
cp -R "$SRC/assets/fonts/ibm-plex-sans" "$SRC/assets/fonts/lilex" .zed/assets/fonts/ # used by GPUI's examples
patch -d .zed -p1 < gpui-web-transparent.patch
