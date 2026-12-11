# 0054: The benchmark

Status: accepted (2026-12-11). Plan §6.7, as far as one machine goes without the client it
is to be compared with.

## Decision

- **`python3 tools/bench/bench.py` measures both programs and writes a table under
  `docs/bench/`**, one file a day, system and processor (a second one that day gets a
  number). Python with nothing added, like the packaging script: it starts programs and
  reads what the system says of them.
- **Each measurement is a scripted run of the release build** (`--check`), watched from
  outside four times a second: `ps` on macOS, `/proc` on Linux. What is measured is the
  second half of the run, when it has settled. Either program has run once just before, so
  a start is a warm one.
- **What the columns are:**
  - *Window drawn after*: from starting the program to the frame of the display after the
    one the window was first drawn for. Loading the libraries is in it.
  - *Something to pick after* (Blitfin): until the grid first has items, for somebody
    coming back, sign-in kept and pictures cached.
  - *Memory*: resident size, the middle one of the samples; *at most* is the largest of
    the whole run. Not what Activity Monitor calls memory, which leaves out what is shared;
    the same measure for whatever it is held against.
  - *Of a processor*: processor time taken over the time passed. 100 % is one core busy.
  - *Frames played*: the frames the picture drew; what decoded them, from mpv's own
    remark; how many mpv left out (`frame-drop-count` and `decoder-frame-drop-count`) and
    showed late (`vo-delayed-frame-count`, which counts only where mpv paces itself by the
    display; it does not here, so that is 0).
  - *Between frames of the window*: with `--frames`, from halfway on, the whole window is
    drawn anew for every frame of the display and the time between two is noted. The usual
    one (the middle one), the longest, and how many took half as long again as usual or
    more: a frame of the display missed.
- **What the programs learned for it**, all of it only in a scripted run: `--frames`; a line
  `check: first frame`, and in Blitfin `check: first items`, said as they happen; and
  `dropped=` and `delayed=` in what a run says of what played. The last comes from
  `Player::late_frames`, which a player answers if it counts such things; nothing decides
  anything by it.
- **The three kinds of file the plan names**: 1080p H.264 and 2160p HDR10 HEVC are the test
  server's (`spikes/fixtures/make-media.sh`). `tools/bench/make-media.sh` makes the third,
  AV1 at 40 Mbit/s, 2160p at 60 frames a second in 10 bits, into `target/bench/`: outside
  the server's library, where a fourth movie would change what the tests count.
- **`--other <name>`** measures a program that is running already, with those it started,
  the same way. That is how the other client gets into the table: a person starts it and
  uses it meanwhile.

## Why not

- **A Rust program in a workspace of its own**, as the plan's `tools/bench` reads: there is
  nothing to compute, and it would have to be built before it could measure a build.
- **Measuring from inside the programs**: the other client cannot be measured that way, and
  a program is not to be believed about itself.
- **A gate**: nothing fails by these numbers. They take a screen that is unlocked and a
  machine left alone, which continuous integration has neither of. The plan's target is
  against a client nobody has measured yet.

## Verification

On the Mac (Apple M3 Pro, macOS 27.2.1, a display at 120 frames a second), the release
builds, runs of 20 seconds: `docs/bench/2026-12-11-macos-arm64.md`.

| What | Result |
|---|---|
| Blit, its list of 120, left alone | 100 MB, 0.1 % of a processor; the window drawn 0.29 s after the start |
| Blit, 1080p H.264 at 30 frames | 160 MB, 15 %; 616 frames, by VideoToolbox, none left out |
| Blit, 2160p HDR10 HEVC at 24 | 229 MB, 17 %; 493 frames, none left out |
| Blit, 2160p AV1 at 60, 40 Mbit/s | 164 MB, 26 %; 1194 frames, 1 left out |
| Blitfin at home, left alone | 139 MB, 0.0 %; the window after 0.32 s, items after 0.35 s |
| the same, drawn anew for every frame | 17 %; 8.33 ms between frames, 183 of 986 a frame or more late, 34 ms at worst |
| Blitfin paging through the library of 120 | 237 MB, 17 %; 175 of 1058 late, 34 ms at worst |
| Blitfin playing the 1080p movie from the server | 240 MB, 15 %; 611 frames, none left out |

**Paging through a library costs no frames**: it misses as many as a window that only
stands there and is drawn anew. **That window misses one frame in six**, which was looked
into as far as this:

| Tried, Blit's list left alone, 4 seconds | Result |
|---|---|
| every frame noted, the window drawn anew for each | 65 to 71 of some 410 late, in whole frames: 16.7, 25 and 33 ms among the 8.3 |
| every frame noted, nothing drawn | 503 of 503 on time, 8.40 ms at worst |
| the window made opaque | 57 and 72 late: the same |
| GPUI's own rules for holding frames back | for windows not in front, low power and heat: the machine was on power and not in low power mode, and the usual 8.33 ms is the display's |

So it is the drawing or the handing over of the picture that now and then takes longer
than the 8.3 ms a frame has, at a sixth of a processor. Where in there is not found.

Later the same day, with the system's sampler (`sample`) on Blit while it ran:

| Looked at | Result |
|---|---|
| playing the 1080p film, 5 seconds, every thread | hardly any at work in the program's own code or mpv's: mpv's thread for the picture in 3 % of the samples, the one for sound in 1.5 %, its core in under 1 %, the window's own thread in under 0.5 % |
| the same, which threads there are | six of mpv's own helpers in Lua (statistics, console, menus and the like), which nothing in these programs reaches |
| those no longer loaded | 25 threads for 31 and 145 MB for 149 while playing; the same frames |
| the list drawn anew for every frame, the window in front | 35 of 452 late in one run, 65 to 71 of some 410 in the earlier ones |
| the same, another program's window the active one | 30 frames a second, 33 ms between two, none late: GPUI's rule for a window not in front |
| the film, the window started behind others | 24 frames drawn and 595 "left out": a window that does not show is not drawn, and mpv counts what it could not show |

So **the sixth of a processor that playing takes is not spent in these programs' code**;
what is left is the system's work for the picture, OpenGL carried out by Metal, which the
sampler does not show. And **a run measures the window only while it is in front and
nothing covers it**: the numbers above were taken so (the usual 8.33 ms and the frames all
drawn say it), and somebody working at the machine meanwhile changes them.

On Linux, in the container of `docs/linux-runs.md`, the debug builds and runs of 8
seconds, for the tool's sake and not for the numbers: every row filled in from `/proc`,
the frames "decoded by nvdec", the file written.

One fault of the tool's own on the way: a program that has ended and is not yet done away
with is still listed, with nothing to its name, and made the processor's share negative.
Such a one is now left out.

Gate: format, lint for both targets and the tests pass.

## Not done, not verified

- **The comparison the plan wants, with Jellyfin Desktop, is not made.** It is not on this
  machine. A person installs it, signs in to the same server, and runs the tool with
  `--other` while browsing and while playing in it; its dropped frames are in its own
  statistics (it has mpv inside). Until then the target, half its memory while browsing
  and no more frames dropped, is not judged. In `docs/qa-checklist.md`.
- **Where the late frames of a window drawn anew come from.** Whether a scroll by the
  wheel, which draws less than everything, misses as many was not measured either: a
  scripted run has keys, and they page.
- A sixth of a processor to play a film that the hardware decodes is more than expected,
  and is the system's side of drawing it as far as the sampler shows. Whether another way
  of handing mpv's picture over costs less was not tried (ADR 0002 has why it is this one).
- The tool does not notice a window that was covered or not in front. Whoever reads a row
  with frames left out by the hundred, or 33 ms between frames, is looking at one.
- The files are test patterns, the AV1 one with noise to spend its bits. A film decodes
  otherwise.
- A scripted run makes no sound; what sound costs is in none of the numbers.
- Starts are warm. A cold one is not measured; the first after a build took Blit 1.1 s.
- The web target is not built yet (plan §5.6), so nothing is held against jellyfin-web.
- No numbers from Linux with release builds: the machine there has no room for them. None
  from Windows.
- With `--other`, a process of the other program that ends meanwhile takes its processor
  time out of the sum.
