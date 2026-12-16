# 2026-12-16: the page beside Jellyfin's own web client

Plan §6.7 asks for this for knowing, with no figure to pass. `node web/bench.mjs` on macOS
27.2.1, Apple M3 Pro, 36 GB: the page as `web/build.sh` makes it (at `e70df0c`) and the web
client that the test server hands out (Jellyfin 12.4.0, under `/web/`), each in Chromium
159.0.8154.6 as Playwright brings it, without a window, 1280 by 720, against that server on
the same machine. Each client signed in once in a profile of its own and was then measured
as somebody coming back, three times; the figures are the middle ones.

| | Blitfin | Jellyfin Web |
| --- | --- | --- |
| a first visit fetches of the client itself | 14.84 MB in 4 files | 2.09 MB in 110 files |
| until home has its pictures, on a first visit | 0.33 s | 0.43 s |
| the same, coming back | 0.28 s | 0.36 s |
| memory at home: the page's process / the drawing one / the whole browser | 222 / 72 / 429 MB | 208 / 92 / 440 MB |
| memory in a library of 120 ("Stacks") | 228 / 73 / 439 MB | 276 / 108 / 537 MB |
| frames while it is scrolled: the middle / 95 in 100 within / the worst | 16.7 / 16.8 / 16.8 ms | 16.7 / 16.7 / 16.8 ms |
| frames more than half again as late as the middle one | 0.0 % | 0.0 % |

## What the rows are

- **A first visit fetches**: the bytes of the client's own files as they came, with nothing
  of them kept by the browser. The script hands Blitfin's out as they are; the server
  hands its client's out compressed (brotli). Compressed the same way Blitfin's four files
  are 3.11 MB (2.93 MB of it the program), and 4.57 MB gzipped. Jellyfin Web fetches more
  when other screens are opened; Blitfin has all of itself from the start.
- **Until home has its pictures**: from asking for the page until it has asked the server
  for at least one picture and then for nothing more for 0.8 s; the time is that of the last
  answer. A picture of each at that moment shows home whole.
- **Memory**: what `ps` says the browser's processes hold (resident), three seconds after
  home and two after the library showed: the one process the page runs in, the one that
  draws for the whole browser, and all of the browser's together.
- **Frames**: the times between the page's own frames (`requestAnimationFrame`) while the
  wheel is turned 40 points every 16 ms, 150 times, which takes either list to its end.
  Jellyfin Web shows the first hundred of the library, as it does by default.

## What they say, and what not

- **Memory**: at home the two hold the same, within what runs differ by. In the library
  Blitfin's page holds a sixth less (228 against 276 MB), and the whole browser a fifth less
  (439 against 537 MB). The plan's aim of half the memory was for the desktop program beside
  Jellyfin Desktop (docs/decisions/0054); a page inside a browser pays for the browser
  either way. The desktop Blitfin held 139 MB at home (`2026-12-11-macos-arm64.md`).
- **To fetch**: Blitfin's page is half again as much as Jellyfin Web fetches for home, like
  for like, and seven times as much handed out as it is. On one machine that is nothing:
  either is there in under half a second. Over a slow line it is the difference, and this
  does not measure it.
- **Frames**: no difference shows in the middle of three. Single runs of Jellyfin Web, tried
  before and after, had one frame late by one more (33 ms) and once by nine (167 ms);
  Blitfin's had none. A browser without a window draws 60 times a second
  whatever the display, and these times say only that neither client kept the page's thread
  for a frame's time while scrolling. They say nothing of what drawing costs the graphics
  processor, nor of a display at 120 a second.
- **One browser, one machine, no network, no window.** Firefox draws the page with WebGL 2
  and was not measured; Safari was not. Tab memory as a browser's own task manager says it
  was not looked at: there was no window to look in.
