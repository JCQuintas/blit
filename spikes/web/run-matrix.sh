#!/usr/bin/env bash
# Runs the web spike checks on Chromium, Firefox and WebKit against the fixture Jellyfin server.
# Prints one JSON line per run. usage: run-matrix.sh <shotDir> [--headed]
# Needs: dist served on 127.0.0.1:8787, the fixture server up (../fixtures), `npm install` done.
set -uo pipefail
cd "$(dirname "$0")"
shots="$1"
shift
direct="$(python3 ../fixtures/stream_url.py sdr)"
for engine in chromium firefox webkit; do
  node drive.mjs "$engine" transparent "$shots" "$@"
  node drive.mjs "$engine" player "$shots" "src=$direct" "$@"
  node drive.mjs "$engine" player "$shots" "src=$direct" backend=webgl "$@"
  node drive.mjs "$engine" player "$shots" "src=$(python3 ../fixtures/hls_url.py sdr)" hls=js "$@"
  node drive.mjs "$engine" player "$shots" "src=$(python3 ../fixtures/hls_url.py sdr)" hls=native "$@"
done
