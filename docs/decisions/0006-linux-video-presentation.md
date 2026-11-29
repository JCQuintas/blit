# 0006: Linux video presentation (Wayland and X11)

Status: **Wayland accepted, tested on wlroots only** (2026-11-29). **X11: fallback confirmed by
test.** Mutter and KWin were not run. Settles D4 on Linux: GPUI over video on Wayland, mpv OSD on X11.

## Wayland

### Context

mpv has no `wid` on Wayland; it connects its own display and creates its own toplevel. D3 therefore
uses our own `wl_subsurface` below GPUI's surface, our own EGL context, and mpv's render API.

GPUI at the pinned rev makes that possible without a patch:

- `gpui::Window` implements `HasWindowHandle` and `HasDisplayHandle`. On Wayland they return the
  real libwayland `wl_surface` and `wl_display` pointers.
- GPUI does not bind `wl_subcompositor` and uses no subsurfaces of its own.
- It sets an opaque region only for an opaque window with server-side decorations, so a transparent
  window lets a surface below show through.

### Decision

Keep D3, as built in `spikes/src/linux_host.rs`:

- Wrap GPUI's `wl_display` in a second wayland-rs connection object with **its own event queue**
  (`Backend::from_foreign_display`), so nothing touches GPUI's dispatching.
- Bind `wl_compositor` and `wl_subcompositor`, create a surface, make it a subsurface of GPUI's
  surface, `place_below` the parent, `set_desync`, and give it an empty input region so pointer
  input goes to GPUI.
- A render thread owns an EGL context (GLES 3) on a `wl_egl_window` for that surface and an
  `mpv_render_context` created with `MPV_RENDER_PARAM_WL_DISPLAY`, which is what lets VAAPI
  hardware decoding work. Swap interval 0: mpv paces frames.
- The window is opened with `WindowBackgroundAppearance::Transparent` and the root view leaves the
  video region unpainted.
- wayland-rs versions must match the ones `gpui_linux` uses, so both share one `wayland-backend`.

### Evidence

Scripted run under headless sway (wlroots) in an Arch container with mpv 0.42.0:

| Machine | Clip | Hardware decoding | Dropped frames |
|---|---|---|---|
| RTX 4070, NVIDIA 620 driver | 4K HDR10 HEVC from the Jellyfin URL, release build | `nvdec` (p010) | 0, including resize sweep and fullscreen |
| Intel HD 530, Mesa | 1080p H.264, release build | `vaapi` (nv12) | 0, including resize sweep and fullscreen |

Screenshots show the video under GPUI's controls on both, windowed and fullscreen
(`docs/spike/img/linux-wayland-subsurface.png`).

### Consequences and open points

- **Only wlroots was tested.** GNOME (Mutter) and KDE (KWin) need a run on a real desktop session.
  Subsurfaces are core protocol, so they are expected to work, but that is not evidence.
- **The video trails the window during a resize.** In a 20 resizes/s sweep a captured frame showed
  the video still at the size from one or two steps earlier. No garbage, just a stale size. Switching
  the subsurface to synchronized mode while resizing would make both update together.
- **Integer scale only.** The spike sets `buffer_scale`; fractional scaling needs `wp_viewporter` on
  the subsurface. Not tested at any scale other than 1.
- **The video rectangle is the whole window** in the spike. The product must also call
  `set_position` when the video is inset, and that takes effect on GPUI's next commit.
- Our event queue is never dispatched after setup. The product should dispatch it (surface
  enter/leave, preferred scale).
- HDR output, pointer input (the empty input region is set but no click was sent), and
  client-side decorations were not tested.
- This is the same render-API host design as macOS (ADR 0002), with EGL instead of CGL.

## X11

### Context

D3 chose `wid` on X11. mpv honors it by creating a child X window. An X child window is always
drawn over its parent's own content, and GPUI draws into the parent.

### Decision

**Use the D4 fallback on X11**: `wid` embedding for video, in-player controls drawn by mpv's OSD
(`osd-overlay`), GPUI for everything else.

### Evidence

Under Xwayland with `vo=gpu-next` (`x11vk`) and `nvdec`: mpv's child window covered the whole GPUI
window and none of GPUI's controls were visible; text sent with `osd-overlay` was drawn by mpv
(`docs/spike/img/linux-x11-wid.png`). Six frames dropped during the resize sweep, none otherwise.

### Consequences and open points

- The player chrome needs a second, OSD-based rendering on X11. The command bus (D8) keeps the
  behavior shared; only drawing differs.
- Mouse input over the video goes to mpv's child window unless mpv is told not to take it
  (`input-cursor=no`, `input-vo-keyboard=no`). Not tested.
- Alternatives if the OSD is not good enough: a separate ARGB top-level GPUI window for controls
  over a video window (needs a compositor), or a Linux `NativeView` upstream.
- Tested under Xwayland only, not a native X server.
