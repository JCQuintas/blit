# 0005: Windows video presentation

Status: **proposed, not tested** (no Windows machine in the spike). Based on reading the GPUI and
mpv sources. Must be validated on hardware before it is accepted.

## Context

D3 chose `wid` embedding with `vo=gpu-next`. On Windows mpv honors `wid`: it creates a `WS_CHILD`
window inside the `HWND` it is given, follows the parent's size, and disables input on the child so
the parent receives the mouse (`video/out/w32_common.c`).

GPUI on Windows renders with Direct3D 11 into a DirectComposition swap chain with premultiplied
alpha, on a window with `WS_EX_NOREDIRECTIONBITMAP`. It creates its composition target with
`CreateTargetForHwnd(hwnd, false)` (`gpui_windows/src/directx_renderer.rs`). The second argument is
`topmost`; as Microsoft documents it, `false` puts the visual tree **behind** the window's child
windows. A child `HWND` owned by mpv would therefore paint over GPUI, and GPUI controls could not be
drawn on the video. This is the airspace risk from plan §10. The ordering was read from the API
documentation and the source, not observed.

`gpui::NativeView` is not implemented on Windows.

## Proposal, in the order to try

1. **`wid` child window under GPUI's visual tree.** Change that one argument to `true` so GPUI's
   composition visuals sit above child windows, and open the window with a transparent background.
   mpv keeps its own swap chain, gpu-next and HDR handling, which is D3 as planned. Cost: a
   one-line GPUI patch, ideally upstreamed as a window option.
2. **mpv's Direct3D 11 render API** (mpv 0.42+) drawing into a texture we own. Presenting that
   texture beneath GPUI needs either the same child-window arrangement as option 1 or a visual
   inside GPUI's composition tree, which is a larger GPUI change (a Windows `NativeView`).
3. **A separate transparent top-level window for controls**, synced to the video rectangle (the
   plan's workaround). No GPUI patch; more window-management edge cases.
4. **mpv OSD controls** (D4 fallback) through the `osd-overlay` command.

## What the hardware test must show

- Option 1: video visible through the transparent region, GPUI controls on top, pointer input
  reaching GPUI, no flicker on resize, HDR passthrough, fullscreen and monitor moves.
- Whether a transparent GPUI window changes DWM behavior (shadow, backdrop, performance).

## Consequences

- Until tested, Windows is the one target that may still need a GPUI patch. Web needed one until
  it was fixed upstream (ADR 0003), which is a reasonable model for option 1 here.
- If option 1 fails, option 2 moves Windows onto the same render-API design as macOS and Wayland.
