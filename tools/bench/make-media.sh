#!/bin/sh
# Makes the one kind of file the benchmark of plan §6.7 plays that the test server's media
# (spikes/fixtures/make-media.sh) has none of: AV1 at a high rate of bits. 2160p, 60 frames
# a second, 10 bits, with noise all over the picture so that the bits are spent.
# Needs ffmpeg with SVT-AV1. Skips what exists.
#
# usage: tools/bench/make-media.sh [<folder>]      (target/bench without one)
set -eu
out="${1:-target/bench}"
mkdir -p "$out"
file="$out/Bench AV1 2160p60.mkv"
[ -f "$file" ] || ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "testsrc2=size=3840x2160:rate=60:duration=30,noise=alls=24:allf=t,format=yuv420p10le" \
  -f lavfi -i "sine=frequency=440:duration=30" \
  -c:v libsvtav1 -preset 10 -b:v 40M -svtav1-params "rc=1" \
  -c:a aac -b:a 128k "$file"
echo "$file"
