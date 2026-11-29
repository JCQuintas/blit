#!/usr/bin/env bash
# Regenerates gpui-web-transparent.patch from the edited files in .zed against a pristine checkout.
# ZED_SRC: zed checkout at the pinned rev (default: cargo's own checkout).
set -euo pipefail
cd "$(dirname "$0")"
SRC="${ZED_SRC:-$(ls -d "$HOME"/.cargo/git/checkouts/zed-*/1ee5d07 | head -1)}"
for file in crates/gpui_web/src/window.rs crates/gpui_wgpu/src/wgpu_renderer.rs; do
  diff -u --label "a/$file" --label "b/$file" "$SRC/$file" ".zed/$file" || true
done > gpui-web-transparent.patch
grep -c '^[+-][^+-]' gpui-web-transparent.patch
