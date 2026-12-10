#!/bin/sh
# Regenerates the clips the integration tests play. Needs ffmpeg. The results are checked in, so
# running the tests needs nothing but libmpv.
#
#   two-tracks.mkv  2 s, 160x90, H.264, two audio tracks (eng "Tone A", por "Tone B"), one
#                   SubRip track (eng)
#   short.mkv       1 s, 96x54, H.264, one audio track
#   surround.mkv    3 s, 96x54, H.264, one audio track of the kind a receiver decodes (Dolby
#                   Digital, AC-3; two channels of it do)
set -eu
cd "$(dirname "$0")"

video() { # size, seconds
    printf '%s' "testsrc=size=$1:rate=25:duration=$2"
}
tone() { # frequency, seconds
    printf '%s' "sine=frequency=$1:sample_rate=44100:duration=$2"
}
x264="-c:v libx264 -preset veryslow -crf 38 -pix_fmt yuv420p -g 5"
aac="-c:a aac -b:a 24k -ac 1"

cat > subs.srt <<'EOF'
1
00:00:00,200 --> 00:00:01,800
A line of dialogue
EOF

# shellcheck disable=SC2086  # the encoder settings are meant to split into words
ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$(video 160x90 2)" -f lavfi -i "$(tone 440 2)" -f lavfi -i "$(tone 880 2)" -i subs.srt \
    -map 0:v -map 1:a -map 2:a -map 3:s $x264 $aac -c:s srt \
    -metadata:s:a:0 language=eng -metadata:s:a:0 title="Tone A" \
    -metadata:s:a:1 language=por -metadata:s:a:1 title="Tone B" \
    -metadata:s:s:0 language=eng \
    -bitexact two-tracks.mkv

# shellcheck disable=SC2086
ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$(video 96x54 1)" -f lavfi -i "$(tone 660 1)" \
    -map 0:v -map 1:a $x264 $aac -bitexact short.mkv

# shellcheck disable=SC2086
ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$(video 96x54 3)" -f lavfi -i "$(tone 550 3)" \
    -map 0:v -map 1:a $x264 -c:a ac3 -b:a 64k -ac 2 -bitexact surround.mkv

rm subs.srt
ls -l ./*.mkv
