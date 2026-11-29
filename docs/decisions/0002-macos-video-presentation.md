# 0002: macOS video presentation

Status: accepted (2026-11-29), tested. **Overrides plan decision D3 for macOS.** Settles D4 for
macOS: GPUI controls over the video, no mpv-OSD fallback.

## Context

D3 chose `wid` embedding with `vo=gpu-next` on macOS. That is not available: mpv's macOS backend
never reads the `wid` option and always opens its own `NSWindow`. `include/mpv/client.h` still says
`wid` works on macOS, but no code backs it. The only way to embed libmpv on macOS is the render
API, and on macOS the render API has two backends: OpenGL and software.

GPUI at the pinned rev has `gpui::NativeView`, which composites an `NSView` beneath GPUI's own
content. Elements painted after it cover it, and GPUI owns the view's frame, order and hit-testing.
It works in an opaque window, so the transparent window that D4 describes is not needed here.

## Decision

- mpv runs with `vo=libmpv`. A `CAOpenGLLayer` subclass with its own CGL context hosts an
  `mpv_render_context` (OpenGL backend). The layer is the backing layer of a plain `NSView`.
- That view is attached with `NativeView::new` and placed in the element tree like any element.
- Rendering runs on a **dedicated render thread**, woken by mpv's update callback, which calls
  `-[CALayer display]` inside a `CATransaction`. `mpv_render_context_render` blocks until the
  frame's target time, so it must not run on the UI thread in steady state.
- A transparent GPUI element painted over the video takes pointer input. Without it the `NSView`
  would receive the clicks.
- `VideoSurface` gets a macOS variant that is "a native view the player owns", not a handle the UI
  passes in.

## Evidence

`spikes/src/video.rs`, release build, 4K HDR10 HEVC from Jellyfin: VideoToolbox hardware decoding,
0 dropped frames windowed and during a resize sweep, 5 during the fullscreen transition, clicks
over the video reach GPUI. Numbers are in `docs/spike/step0-report.md`.

## Consequences

- **The same render-API host is needed for Wayland** (D3) and is available for Windows through
  Direct3D 11 since mpv 0.42. `player-mpv` should be built around the render API, with `wid` as
  the exception rather than the rule.
- On mpv 0.42 the render API uses the older `vo_gpu` renderer. From mpv 0.43 (client API 2.7) it
  uses gpu-next by default, so D3's renderer goal comes back without changing this design.
- **OpenGL is deprecated on macOS.** It still ships in macOS 27 and is what IINA and mpv's own
  cocoa-cb use. If Apple removes it, the alternatives are the software backend or waiting for a
  Metal/Vulkan render API in mpv. This is the main long-term risk of this decision.
- **HDR output is untested** (no EDR display here). `CAOpenGLLayer` supports EDR with a float
  pixel format, a PQ colorspace and `wantsExtendedDynamicRangeContent`, plus mpv's `target-trc`,
  `target-prim` and `target-peak`. That needs its own check on an XDR display.
- mpv keeps rendering while the window is minimized. The player should stop video output when the
  surface is not visible.
- mpv reports `time-pos` once per frame. Position updates must be throttled before they reach UI
  state (ADR 0004).
- Teardown order matters: free the render context with the CGL context current, let the event
  thread see `MPV_EVENT_SHUTDOWN`, then destroy the core.
- Still to test: a user's live-resize drag, moving between monitors with different scale factors.
