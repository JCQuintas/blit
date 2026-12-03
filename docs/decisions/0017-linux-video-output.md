# 0017: Linux video output in the player

Status: accepted (2026-12-04). Carries the Step 0 result for Linux (ADR 0006) into the product
crates, as ADR 0013 did for macOS.

## Decision

- **Wayland: a surface of the player's below the window's** (`crates/player-mpv/src/wayland.rs`),
  as in the spike: a second wayland-rs connection object over the window's `wl_display` with its
  own event queue, a `wl_subsurface` placed below the window's surface with an empty input
  region, an EGL (OpenGL ES 3) context on it, and mpv's render API on a render thread, told the
  `wl_display` so that it can decode on the GPU. The window is opened transparent and paints
  nothing where the picture is.
- **Two halves, as on macOS.** `WaylandVideo` is the UI's: it is told the window's size and
  scale. The player keeps what it needs to stop the drawing, and does so before mpv shuts down.
  `MpvPlayer::create_wayland_video` makes both; `attach_surface(VideoSurface::Wayland { .. })`
  then succeeds.
- **X11: mpv's own child window**, through `attach_surface(VideoSurface::Xcb { .. })`. It covers
  what the window draws, so nothing of the UI shows over the picture there. The fallback of
  ADR 0006 (controls drawn by mpv) is not built yet.
- **The window code no longer knows platforms.** `crates/app/src/picture.rs` has one type for
  "where the picture goes in this window": a view in the window (macOS), a surface below it
  (Wayland), a child window over it (X11), nothing (elsewhere, sound only).
- **mpv's remarks are forwarded when asked for.** With a program's log level at `info` or
  below, mpv's own "info" lines reach the log (which decoder it picked, which output). That is
  how the decoders below were read.

## Verified

Throwaway Arch containers (mpv 0.42.0, headless sway) on the two machines of the spike, with the
`blit` program and its scripted check:

| Machine | Window system | Clip | Decoding, in mpv's words | Result |
|---|---|---|---|---|
| RTX 4070, NVIDIA 620 driver | Wayland | 1080p H.264 | `nvdec`, `cuda[nv12]` | 5.80 s after 6 s, 180 frames, label over the picture |
| same | Wayland | 4K HDR10 HEVC | `nvdec`, `cuda[p010]` | 5.71 s after 6 s, 143 frames |
| same | X11 (Xwayland) | 1080p H.264 | not read | 6.47 s after 8 s; the picture covers the label, as expected |
| Intel HD 530, Mesa | Wayland | 1080p H.264 | `vaapi`, `vaapi[nv12]` | 7.63 s after 8 s, 239 frames, label over the picture |

- Closing the window through the compositor (`swaymsg kill`) ends the program with exit code 0.
- On the first machine the whole workspace passed format, lint and all 118 tests, the mpv tests
  included. The second machine ran the binary built on the first.

## Not done, not verified

- Only wlroots (sway). GNOME and KDE still need a real desktop session (ADR 0006).
- Whole-number scales only; the picture's event queue is not dispatched; the picture is always
  the whole window. All three are noted where they live in the code.
- X11: the controls drawn by mpv, and where pointer input goes. Only Xwayland was run.
- The scripted check ends the program abruptly, and on Linux the graphics library GPUI uses then
  logs two EGL errors while the process exits. A normal close does not. Not looked into further.
- Blitfin was not run on Linux: the test Jellyfin server only listens on the development Mac. It
  uses the same window and player as Blit.
- No sound was heard: the containers have no audio device (mpv says so and plays on).
