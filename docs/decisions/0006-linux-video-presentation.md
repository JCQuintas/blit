# 0006: Linux video presentation (Wayland and X11)

Status: **proposed, not tested** (no Linux machine in the spike). Based on reading the GPUI and mpv
sources. Must be validated on hardware before it is accepted.

## Wayland

### Context

mpv has no `wid` on Wayland; it connects its own display and creates its own toplevel. D3 therefore
uses our own `wl_subsurface` below GPUI's surface, our own EGL context, and mpv's render API.

What the GPUI source shows at the pinned rev:

- `gpui::Window` implements `HasWindowHandle` and `HasDisplayHandle`. On Wayland they return the
  real libwayland `wl_surface` and `wl_display` pointers.
- GPUI does not bind `wl_subcompositor` and uses no subsurfaces of its own.
- It sets an opaque region only for an opaque window with server-side decorations. A transparent
  window has none, so a surface placed below can show through.
- The renderer asks for a premultiplied-alpha surface and clears to transparent.

### Proposal

Keep D3: bind `wl_subcompositor` on the shared `wl_display` using **our own event queue**, create a
subsurface of GPUI's surface, `place_below` it, attach a `wl_egl_window`, and render with the
OpenGL render API. Pass `MPV_RENDER_PARAM_WL_DISPLAY` so VAAPI hardware decoding works. No GPUI
patch is expected.

### What the hardware test must show

- The subsurface appears under GPUI content and tracks position and size. Subsurface position and
  order are parent state, applied when GPUI commits its surface, which happens on each presented
  frame.
- Pointer input lands on GPUI's surface (give the subsurface an empty input region).
- Resize without flicker, fractional scaling, fullscreen, VAAPI zero-copy.
- At least GNOME (Mutter), KDE (KWin) and one wlroots compositor.

Per plan §7, if this layering turns out not to be achievable with the exposed handles, stop and
report.

## X11

### Context

D3 chose `wid` on X11. mpv honors it by creating a child X window. An X child window is always
drawn over its parent's own content, and GPUI draws into the parent. GPUI controls cannot appear
over an mpv child window in the same X window, whatever visual the window uses.

### Proposal

**Start with the D4 fallback on X11**: `wid` embedding for video, in-player controls drawn by mpv's
OSD (`osd-overlay`), GPUI for everything else. X11 is the shrinking target; the fallback costs the
least and keeps gpu-next.

Alternatives to evaluate only if the fallback is not good enough: a separate ARGB top-level GPUI
window for controls over a video window (needs a compositor, more window-manager edge cases), or a
Linux `NativeView` upstream.

### What the hardware test must show

- `wid` playback with gpu-next and hardware decoding in a region of a GPUI window, with correct
  resize, fullscreen and focus behavior.
- That OSD-drawn controls are acceptable: input still goes through GPUI and the command bus.

## Consequences

- Two overlay strategies on Linux (GPUI over video on Wayland, mpv OSD on X11) mean the player
  chrome needs a second, OSD-based rendering on X11. The command bus (D8) keeps behavior shared.
- `player-mpv` needs both hosts on Linux: render API (Wayland) and `wid` (X11).
