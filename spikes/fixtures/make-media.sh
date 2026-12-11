#!/usr/bin/env bash
# Generates synthetic spike media into spikes/fixtures/media (gitignored).
# Needs ffmpeg with libx265 + libx264. Idempotent: skips files that exist.
set -euo pipefail
cd "$(dirname "$0")"
M=media/Movies
hdr="$M/Spike 4K HDR10 (2026)/Spike 4K HDR10 (2026).mkv"
sdr="$M/Spike 1080p H264 (2026)/Spike 1080p H264 (2026).mp4"
long="$M/Spike Long 480p (2026)/Spike Long 480p (2026).mp4"
mkdir -p "$(dirname "$hdr")" "$(dirname "$sdr")" "$(dirname "$long")"

# 4K HDR10: testsrc2 dimmed to ~600 nit peak, tagged BT.2020 / PQ with HDR10 static metadata.
[ -f "$hdr" ] || ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "testsrc2=size=3840x2160:rate=24:duration=30" \
  -f lavfi -i "sine=frequency=440:duration=30" \
  -vf "lutrgb=r=val*0.7:g=val*0.7:b=val*0.7,scale=out_color_matrix=bt2020nc:out_range=tv,format=yuv420p10le" \
  -c:v libx265 -preset ultrafast -crf 20 -tag:v hvc1 \
  -x265-params "hdr10=1:repeat-headers=1:colorprim=bt2020:transfer=smpte2084:colormatrix=bt2020nc:master-display=G(13250,34500)B(7500,3000)R(34000,16000)WP(15635,16450)L(10000000,1):max-cll=1000,400:log-level=error" \
  -color_primaries bt2020 -color_trc smpte2084 -colorspace bt2020nc -color_range tv \
  -c:a aac -b:a 128k "$hdr"

# 1080p SDR H.264, 2 s GOP, for browser direct play / HLS.
[ -f "$sdr" ] || ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "testsrc2=size=1920x1080:rate=30:duration=60" \
  -f lavfi -i "sine=frequency=440:duration=60" \
  -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p -g 60 \
  -c:a aac -b:a 128k -movflags +faststart "$sdr"

# Six minutes at 480p. Jellyfin keeps a resume position only for items of five minutes or more
# (MinResumeDurationSeconds), so resuming needs a clip this long. Small on purpose.
[ -f "$long" ] || ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "testsrc2=size=854x480:rate=24:duration=360" \
  -f lavfi -i "sine=frequency=330:duration=360" \
  -c:v libx264 -preset veryfast -crf 30 -pix_fmt yuv420p -g 48 \
  -c:a aac -b:a 64k -movflags +faststart "$long"

# A poster and a backdrop next to each clip, which Jellyfin takes as the item's images. A
# different test pattern per clip, so they can be told apart in a grid.
artwork() { # <clip> <lavfi source>
  local dir
  dir="$(dirname "$1")"
  [ -f "$dir/poster.jpg" ] || ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$2=size=600x900" -frames:v 1 -update 1 -q:v 3 "$dir/poster.jpg"
  [ -f "$dir/backdrop.jpg" ] || ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$2=size=1280x720" -frames:v 1 -update 1 -q:v 3 "$dir/backdrop.jpg"
}
artwork "$hdr" mandelbrot
artwork "$sdr" testsrc2
artwork "$long" smptehdbars

# A show of two seasons with two short episodes each, for everything that is about series:
# small clips, a poster for the show, and a wide picture next to each episode.
#
# The second season's episodes have two audio tracks and two subtitle tracks inside the file,
# English then Portuguese. The first audio track is the file's default and no subtitles are:
# which ones play is for the server to say from what the user prefers. The second tone is
# higher, and a subtitle line every five seconds says its language ("Line 5", "Linha 5").
# The last episode also has subtitles that are pictures (make_pgs.py), once as Blu-ray discs
# have them (French) and once as DVDs do (German). A player draws either itself. Beside a
# video it converts, a server hands the first over as a file and can only draw the second
# into the picture.
S="media/Shows/Spike Show (2026)"
episode() { # <season> <episode> <lavfi source>
  local dir file lines word n tracks=() pictures_in=() pictures_out=()
  dir="$S/Season 0$1"
  file="$dir/Spike Show S0$1E0$2"
  mkdir -p "$dir"
  if [ ! -f "$file.mkv" ]; then
    if [ "$1" = 2 ]; then
      lines="$(mktemp -d)"
      for word in Line Linha; do
        for n in 0 5 10 15; do
          printf '%d\n00:00:%02d,000 --> 00:00:%02d,000\n%s %d\n\n' \
            $((n / 5 + 1)) "$n" $((n + 4)) "$word" "$n"
        done > "$lines/$word.srt"
      done
      if [ "$2" = 2 ]; then
        python3 make_pgs.py "$lines/pictures.sup" 426 240 0 5 10 15
        # Each caption ends where the pictures say it is cleared. Left to itself, ffmpeg
        # writes the ones for a DVD without an end, and the last of them makes the file
        # forty-nine days long.
        pictures_in=(-fix_sub_duration -i "$lines/pictures.sup")
        pictures_out=(-map 5:s -c:s:2 copy -metadata:s:s:2 language=fra -disposition:s:2 0
          -map 5:s -c:s:3 dvdsub -metadata:s:s:3 language=deu -disposition:s:3 0)
      fi
      tracks=(-f lavfi -i "sine=frequency=900:duration=20" -i "$lines/Line.srt" -i "$lines/Linha.srt"
        ${pictures_in[@]+"${pictures_in[@]}"}
        -map 0:v -map 1:a -map 2:a -map 3:s -map 4:s -c:s srt -default_mode infer_no_subs
        -metadata:s:a:0 language=eng -metadata:s:a:1 language=por
        -metadata:s:s:0 language=eng -metadata:s:s:1 language=por
        # Said for each: ffmpeg marks the first track of a kind as the default otherwise.
        -disposition:a:0 default -disposition:a:1 0 -disposition:s:0 0 -disposition:s:1 0
        ${pictures_out[@]+"${pictures_out[@]}"})
    fi
    # Written this way for the bash of macOS, which takes an empty list for an unset one.
    ffmpeg -hide_banner -loglevel error -y \
      -f lavfi -i "$3=size=426x240:rate=24:duration=20" \
      -f lavfi -i "sine=frequency=$((300 + 100 * $2)):duration=20" \
      ${tracks[@]+"${tracks[@]}"} \
      -c:v libx264 -preset veryfast -crf 30 -pix_fmt yuv420p -g 48 -c:a aac -b:a 64k "$file.mkv"
    [ -z "${lines:-}" ] || rm -r "$lines"
  fi
  [ -f "$file-thumb.jpg" ] || ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "$3=size=640x360" -frames:v 1 -update 1 -q:v 3 "$file-thumb.jpg"
}
episode 1 1 testsrc
episode 1 2 smptebars
episode 2 1 rgbtestsrc
episode 2 2 yuvtestsrc
[ -f "$S/poster.jpg" ] || ffmpeg -hide_banner -loglevel error -y \
  -f lavfi -i "pal75bars=size=600x900" -frames:v 1 -update 1 -q:v 3 "$S/poster.jpg"

# What a page about one item shows: a plot, a tagline, genres, people, a rating and a date, in
# the files Jellyfin reads them from. No <title>: the items keep the names their folders give
# them. Dates and ratings differ in order from the names and from when the files were made,
# so that every way of sorting a library gives a different first item.
about() { # <file> <root element> <rating> <date> <plot> <further elements>
  [ -f "$1" ] || cat > "$1" <<EOF
<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<$2>
  <plot>$5</plot>
  <rating>$3</rating>
  <mpaa>PG</mpaa>
  <premiered>$4</premiered>
  <genre>Test pattern</genre>
  <studio>Blitfin Fixtures</studio>
$6
</$2>
EOF
}
person() { # <name> <role>
  printf '  <actor><name>%s</name><role>%s</role><type>Actor</type></actor>\n' "$1" "$2"
}
about "$(dirname "$hdr")/movie.nfo" movie 8.1 2026-03-14 \
  "A slow look at the Mandelbrot set, dimmed to six hundred nits." \
  "  <tagline>Thirty seconds of very bright colours.</tagline>
  <genre>High dynamic range</genre>
  <director>Grace Example</director>
$(person "Ada Example" "The Set")
$(person "Benoit Example" "The Edge")"
about "$(dirname "$sdr")/movie.nfo" movie 6.4 2026-05-02 \
  "A minute of moving bars and a counter, for players that want something ordinary." \
  "  <tagline>Nothing to see here, at thirty frames a second.</tagline>
  <director>Grace Example</director>
$(person "Ada Example" "The Counter")"
about "$(dirname "$long")/movie.nfo" movie 7.2 2026-02-08 \
  "Six minutes of bars, long enough for a server to remember where somebody stopped." \
  "  <tagline>It goes on.</tagline>
  <genre>Slow</genre>
$(person "Linus Example" "The Bars")"
about "$S/tvshow.nfo" tvshow 7.9 2026-04-01 \
  "Two seasons of two episodes, twenty seconds each: a show in every way that matters to a client." \
  "$(person "Ada Example" "Herself")"

# Subtitles as files of their own next to the long clip, in two languages, which the server
# offers to a client apart from the video. A line every ten seconds that says when it is, so
# a picture taken at any moment shows whether they are in step.
subtitles() { # <file> <word for "second">
  [ -f "$1" ] || for n in $(seq 0 35); do
    printf '%d\n00:%02d:%02d,000 --> 00:%02d:%02d,000\n%s %d\n\n' \
      $((n + 1)) $((n / 6)) $((n % 6 * 10)) $((n / 6)) $((n % 6 * 10 + 8)) "$2" $((n * 10))
  done > "$1"
}
subtitles "${long%.mp4}.en.srt" "Second"
subtitles "${long%.mp4}.pt.srt" "Segundo"

# A library of its own with many small movies, for whatever wants more than fits a window and
# more than one page of a hundred: 120 of them, each the same two seconds of a test pattern.
# Their names spread over the alphabet unevenly, and some letters have none; the last five
# begin with an article, which the server leaves out when it sorts, or with a number. Each has
# one of 66 years, a rating, a date, and one or two of fourteen genres, from its place in the
# list. Its poster is of one colour, and the colours go round once from the first name to the
# last, so a picture of the grid shows how far along it is.
K=media/Stacks
seconds=(Bars Burst Field Grid Lines Ramp Sweep Tone Wedge)
genres=(Animation Comedy Crime Documentary Drama Fantasy History Horror Music Mystery Romance
  "Science fiction" Thriller Western)
clip=""
n=0
stacked() { # <name>: the next movie of the stacks
  local year dir file second
  year=$((1960 + n * 7 % 66))
  dir="$K/$1 ($year)"
  file="$dir/$1 ($year)"
  mkdir -p "$dir"
  if [ ! -f "$file.mp4" ]; then
    if [ -z "$clip" ]; then
      clip="$(mktemp -d)/clip.mp4"
      ffmpeg -hide_banner -loglevel error -y \
        -f lavfi -i "testsrc2=size=320x180:rate=12:duration=2" \
        -c:v libx264 -preset veryfast -crf 32 -pix_fmt yuv420p "$clip"
    fi
    cp "$clip" "$file.mp4"
  fi
  [ -f "$dir/poster.jpg" ] || ffmpeg -hide_banner -loglevel error -y \
    -f lavfi -i "color=c=0xc0392b:size=300x450,hue=h=$((n * 3))" \
    -frames:v 1 -update 1 -q:v 5 "$dir/poster.jpg"
  # Every third has a second genre, never the same as its first.
  second=""
  [ $((n % 3)) -ne 0 ] || second="  <genre>${genres[$(((n / 3 + 5) % 14))]}</genre>"
  [ -f "$dir/movie.nfo" ] || cat > "$dir/movie.nfo" <<EOF
<?xml version="1.0" encoding="utf-8" standalone="yes"?>
<movie>
  <plot>Number $((n + 1)) of the stacks: two seconds of a test pattern.</plot>
  <rating>$((1 + n * 37 % 9)).$((n * 13 % 10))</rating>
  <premiered>$(printf '%d-%02d-%02d' "$year" $((n % 12 + 1)) $((n * 5 % 28 + 1)))</premiered>
  <genre>${genres[$((n % 14))]}</genre>
$second
  <studio>Blitfin Stacks</studio>
</movie>
EOF
  n=$((n + 1))
}
for first in Amber:9 Birch:6 Cobalt:7 Dune:5 Ember:3 Fjord:6 Garnet:5 Harbor:6 Indigo:2 \
  Juniper:3 Kelp:2 Lichen:7 Marble:9 Nectar:3 Ochre:2 Pewter:7 Russet:6 Sable:9 Tundra:8 \
  Umber:1 Velvet:2 Willow:5 Yarrow:1 Zinc:1; do
  for ((s = 0; s < ${first#*:}; s++)); do
    stacked "${first%:*} ${seconds[$s]}"
  done
done
for name in "The Meadow" "The Orchard" "A Lantern" "12 Angles" "7 Hills"; do
  stacked "$name"
done
[ -z "$clip" ] || rm -r "$(dirname "$clip")"

echo "Stacks: $(find "$K" -name '*.mp4' | wc -l | tr -d ' ') movies"
ls -lh "$hdr" "$sdr" "$long" "$M"/*/poster.jpg "$M"/*/backdrop.jpg "$M"/*/movie.nfo \
  "$M"/*/*.srt "$S"/*/*.mkv "$S/poster.jpg" "$S/tvshow.nfo"
