# 0013: macOS video output in the player, and the first app window

Status: accepted (2026-12-02). Carries the Step 0 result for macOS (ADR 0002) into the product
crates, and adds the `app` crate in its smallest form so the result can be seen.

## Decision

- **The host from the spike moved into `player-mpv`** (`src/macos.rs`): an `NSView` hosting a
  `CAOpenGLLayer` subclass, an OpenGL context of its own, mpv's render API drawing into the
  layer, and a render thread woken by mpv when a frame is ready. `player-mpv` still does not
  depend on GPUI: it hands out a pointer to the view.
- **Two halves.** `VideoView` is the view. It belongs to the UI, which embeds it with
  `gpui::NativeView` and keeps it on the main thread. What the player keeps is only what it needs
  to stop the drawing and free the render context, which has to happen before mpv is shut down
  and happens when the player is dropped.
- **`MpvPlayer::create_video_view` makes the view; `attach_surface(VideoSurface::AppKit)` then
  succeeds.** The trait's `attach_surface` returns nothing the UI could embed, so on macOS the
  view comes from the concrete player before it is handed to the session. The documentation of
  `VideoSurface::AppKit` said "the player owns an `NSView` that the UI embeds"; it now says what
  is the case: the view is the UI's, the drawing is the player's.
- **Differences from the spike's host.** The render context sits behind a mutex that is held
  for a whole draw, so it cannot be freed while a frame is being drawn; the spike read a pointer
  first and locked afterwards. The OpenGL context and pixel format are released when their last
  user lets go. What mpv's update callback points to is freed after the callback is unset.
  Failures are returned instead of asserted, except for one broken-invariant check inside an
  Objective-C method that has no way to report.
- **Hardware decoding is on** (`hwdec=auto-safe`), as tested in the spike.
- **`app` is one window for now**: `blitfin <file or address>` plays it through
  `PlaybackSession` with the local authority, `MpvPlayer` and the video view, with one GPUI
  element above the picture (state and position). A click is wired to toggle pause, which the
  scripted run does not exercise. `--check <seconds>` plays
  that long without sound, prints state, position and frames drawn, and exits with 0 only if
  frames were drawn and the position moved; `--shot <png>` saves a picture of the window.

## Verified

On macOS (Darwin 27.2, Apple silicon), mpv 0.42, GPUI at the pin of ADR 0001, with the two Step 0
clips:

- 1080p H.264: after 5 s the position was 4.73 s with 145 frames drawn; 4K HDR10 HEVC: 84 frames
  in 4 s. In both pictures of the window the GPUI label is above the video.
- Six scripted runs in a row started, played and shut down cleanly.
- A file that is not media ends with `mpv: unrecognized file format`, exit code 1, and an idle
  session. That run found a session bug (a failed load stayed "loading" for good), fixed with a
  test in `crates/player/tests/seams.rs`.

## Not done, not verified

- Resizing, full screen, minimising, moving between screens of different density, HDR output:
  shown in the spike with the spike's host, not repeated with this one.
- The app does not arm a timer for the session's scheduled commands yet (nothing schedules any
  with the local authority), and the whole window re-renders on every position report. Both go
  with the real UI (ADR 0004).
- Video output on Linux and Windows (ADRs 0006 and 0005). On those the app compiles to sound
  only; that build has not been run.
