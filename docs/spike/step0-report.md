# Step 0 spike report

Date: 2026-11-29, updated 2026-12-02. Scope: PLAN.md §7. All results were produced at GPUI rev
`1ee5d079`. The pin has since moved to `e442ac5b`; macOS and web were re-run there with the same
results, Linux was not ([ADR 0001](../decisions/0001-gpui-pin-and-toolchain.md)). Machines:

- macOS and web: Apple M3 Pro, macOS 27.2, one LG UltraFine display (3840×1620 pt at 2x, 120 Hz,
  no HDR/EDR).
- Linux: an RTX 4070 machine (NVIDIA 620 driver) and an Intel HD 530 machine (Mesa), each through
  an Arch container with mpv 0.42.0 and a headless sway compositor. No physical display involved.

## Summary

| Target | Status | Overlay strategy | GPUI patch needed |
|---|---|---|---|
| macOS | **Works** (tested) | GPUI over video | No |
| Web: Chromium, Firefox, WebKit | **Works** (tested) | GPUI over video | No, since `e442ac5b` (fixed upstream) |
| Linux Wayland | **Works** (tested on wlroots; Mutter and KWin not run) | GPUI over video | No |
| Linux X11 | Tested: mpv's window covers GPUI | mpv OSD fallback | No |
| Windows | Not tested (no hardware) | Proposed: GPUI over video | Probably a 1-line patch |

Two things in the plan's stop-and-report list came up:

1. **Web needed patched GPUI** for the WebGPU path at the first pin: `gpui_web` ignored
   `WindowBackgroundAppearance` and the WebGPU canvas stayed opaque. Reported upstream as
   zed-industries/zed#67602 and fixed there the next day (zed#67631). The current pin includes the
   fix, so no patch is carried ([ADR 0003](../decisions/0003-web-video-presentation.md)).
2. **Wayland subsurface layering is achievable** with the handles GPUI exposes, with no GPUI change
   ([ADR 0006](../decisions/0006-linux-video-presentation.md)).

## Corrections to PLAN.md §2 ("verified" facts)

Checked against mpv source (master, 2026-11-28) and the installed mpv 0.42.0 headers.

- **`--wid` does not work on macOS.** No macOS file reads the option; the Swift backend always
  opens its own `NSWindow` (`video/out/mac/common.swift`). It still works on Windows and X11.
- **The render API is no longer OpenGL/software only.** mpv 0.42 (client API 2.6) added a
  Direct3D 11 backend (`mpv/render_d3d11.h`). mpv master (client API 2.7, the future 0.43) adds
  `MPV_RENDER_PARAM_RENDERER` and renders with **gpu-next by default** through the render API.
  There is still no Vulkan or Metal render API.
- **GPUI on Linux renders with wgpu** now (`gpui_wgpu`), not blade.
- **GPUI has a native-view API on macOS**: `gpui::NativeView` composites an `NSView` beneath GPUI
  content. No transparent window is needed there.

## macOS (tested)

Design: [ADR 0002](../decisions/0002-macos-video-presentation.md). Code: `spikes/src/video.rs`,
`mac_gl.rs`, `mpv.rs`.

![GPUI controls over a 4K HDR10 clip](img/macos-windowed.png)

Scripted run (`video --auto`), release build, 4K HDR10 HEVC 24 fps direct-played from Jellyfin
12.4.0, `hwdec=auto-safe`:

| Stage | Dropped frames (cumulative) | Layer size (px) | RSS | CPU (one core) |
|---|---|---|---|---|
| Windowed, 4.5 s in | 0 | 1920×1200 | 169 MB | 23 % |
| Resize sweep (40 resizes in 2 s) | 0 | varies | 182 MB | 35 % |
| Fullscreen | 5 (all during the transition) | 7680×3240 | 168 MB | 18 % |
| Windowed again | 5 | 1828×1090 | 184 MB | 13 % |
| Minimized 2.5 s | 35 (not visible) | – | 195 MB | 4 % |
| Restored | 40, then stable | 1828×1090 | 205 MB | 11 % |
| Paused | – | – | 206 MB | 0.9 % |

- Hardware decoding: `videotoolbox` (HEVC, `p010`), confirmed by mpv's `hwdec-current`.
- A click over the video reaches GPUI and a click on a GPUI button reaches the button (synthesized
  `NSEvent`s sent through `-[NSWindow sendEvent:]`).
- No flicker or garbage in screenshots taken mid-resize and in fullscreen.

Not covered:

- **HDR output.** The display has no EDR, so only HDR→SDR tone mapping ran.
- **Moving between monitors with different DPI.** One display.
- **A user's live-resize drag.** The sweep resizes programmatically, which is a different AppKit path.
- Dropped frames come from mpv's counters; nothing measured presentation timing independently.

## Linux (tested)

Design: [ADR 0006](../decisions/0006-linux-video-presentation.md). Code: `spikes/src/linux_host.rs`
and the same `video.rs` as macOS.

![Wayland: video in our subsurface under GPUI's transparent surface](img/linux-wayland-subsurface.png)

Same scripted run as macOS, without the click and minimize steps:

| Session | Machine | Clip | Decoding | Dropped frames | RSS | CPU (one core) |
|---|---|---|---|---|---|---|
| Wayland (sway) | RTX 4070 | 4K HDR10 HEVC from the Jellyfin URL | `nvdec` | 0 | 800–840 MB | 15–32 % |
| Wayland (sway) | Intel HD 530 | 1080p H.264 file | `vaapi` | 0 | 196–209 MB | 22–36 % |
| X11 (Xwayland) | RTX 4070 | 1080p H.264 file, debug build | `nvdec` | 6, during the resize sweep | – | – |

- **Wayland**: video shows under GPUI's controls, windowed and fullscreen, on both GPU stacks.
- During the resize sweep a captured frame showed the video one or two steps behind the window
  size. No garbage.
- **X11**: mpv's `wid` child window covers the GPUI window entirely. None of GPUI's controls are
  visible; text drawn through mpv's `osd-overlay` is.

![X11: mpv's child window covers GPUI; only mpv's own OSD text shows](img/linux-x11-wid.png)

Not covered: GNOME and KDE compositors, fractional scaling, HDR output, pointer input on Linux, a
native X server, a real monitor. Weston's headless backend could not run GPUI at all (it offers no
`wl_seat`).

## Web (tested)

Design: [ADR 0003](../decisions/0003-web-video-presentation.md). Code: `spikes/web/`.

![Transparent GPUI canvas over a video element, WebGPU](img/web-chromium-webgpu.png)

Playwright runs against the fixture server, 1080p H.264 clip. "Pass" means: playback time advances,
GPUI's Pause button pauses, a click on the video area toggles pause through GPUI, a click on GPUI's
seek bar seeks, and GPUI's Fullscreen button fullscreens the whole page.

| Browser | Renderer picked | Direct play | HLS via hls.js (MSE) | Native HLS | Text input |
|---|---|---|---|---|---|
| Chromium 159, headless | WebGPU | Pass | Pass | Pass | Pass |
| Chromium 159, `backend=webgl` | WebGL2 | Pass | – | – | – |
| Firefox 159, headless | WebGL2 (fallback) | Pass | Pass | No native HLS | Pass |
| Firefox 159, headed | WebGPU | Pass | – | – | – |
| WebKit 27.2 (Playwright build), headless | WebGPU | Pass | Pass | Pass | Pass |
| Google Chrome 158, headed | WebGPU | Pass; fullscreen not automatable | – | – | – |
| Google Chrome 157, the user's own | WebGPU | Renders correctly; fullscreen confirmed by hand | – | – | – |

- **Chrome fullscreen was confirmed by hand** by the user: video and controls both show. Automation
  could not check it, because headed Chrome rejects `requestFullscreen` from automation-driven
  clicks ("not granted"), even from a plain DOM handler with no GPUI involved. Headless Chromium,
  headed Firefox and WebKit accept it.
- **Safari itself was not driven**, only Playwright's WebKit build.
- **Text input** used GPUI's own `examples/input.rs`, unmodified, at the first pin only. Typed text
  lands in the field.
  Composition was tested with synthetic events only, not a real IME.
- **Non-Latin text renders as tofu** with the bundled fonts (see the ADR).

![Text typed into a GPUI text field in WebKit; the composed character has no glyph](img/web-webkit-text-input.png)

Size and startup (release, `opt-level = "s"`, LTO, no `wasm-opt`):

| | Value |
|---|---|
| `player_bg.wasm` | 9.62 MB raw, **2.99 MB gzipped** |
| `input_bg.wasm` (upstream example, first pin) | 11.07 MB raw, 3.65 MB gzipped |
| Time to first GPUI render, Chromium | 70–180 ms |
| Time to first GPUI render, Firefox | 370–530 ms |
| Time to first GPUI render, WebKit | 130 ms–1.2 s |

Startup is `performance.now()` at the first GPUI view render, served from localhost, so it has no
network transfer in it.

## UI state model (tested)

Design: [ADR 0004](../decisions/0004-ui-state-render-boundaries.md). Code: `spikes/src/grid.rs`.
5,000 cards in a virtualized grid (32 visible) plus a seek bar. Counts are `render` calls.

| Child views embedded as | 20 position ticks | 1 watched toggle on a visible card |
|---|---|---|
| All cached (`.cached(..)`) | seek bar 20, root 20, grid 0, cards 0 | card 32, grid 1, root 1 |
| Cards and seek bar cached, grid not | seek bar 20, root 20, grid 20, cards 0 | **card 1**, grid 1, root 1 |
| Nothing cached | seek bar 20, root 20, grid 20, cards 960 | card 48, grid 1, root 1, seek bar 1 |

Toggling an off-screen card renders nothing in any mode.

## Jellyfin 12.4.0 findings

All checked against the server's `/api-docs/openapi.json` and the running server.

- The spec documents **no HLS routes**. The only spec-backed way to get one is
  `POST /Items/{itemId}/PlaybackInfo` and the opaque `MediaSources[].TranscodingUrl` it returns.
- That `TranscodingUrl` carries the access token as an `ApiKey` query parameter, put there by the server.
- `GET /Videos/{itemId}/stream?static=true` has `security: none` in the spec and serves without any
  token.
- Default CORS is `Access-Control-Allow-Origin: *` on API, preflight and media responses, so a web
  build on another origin works with no server configuration.

## Build notes

- GPUI at the pinned rev needs **Rust 1.100.0** (1.98.1 fails on an unstable library feature).
- Xcode 27 does not ship the Metal compiler by default. Either run
  `xcodebuild -downloadComponent MetalToolchain` or build GPUI with `runtime_shaders` (the spike does).
- Homebrew's `mpv.pc` cannot be resolved with `pkg-config --libs` (keg-only dependencies);
  `--variable=libdir` works.
- `rustup` picks the toolchain from the working directory, so `rust-toolchain.toml` lives at the repo root.

## Reproducing

```sh
brew install mpv pkgconf                      # libmpv 0.42
cargo install wasm-bindgen-cli --version 0.2.129 --locked
bash spikes/fixtures/make-media.sh            # synthetic 4K HDR10 + 1080p clips
docker run -d --name blitfin-spike-jellyfin -p 127.0.0.1:8096:8096 \
  -v "$PWD/spikes/fixtures/jellyfin-config:/config" -v "$PWD/spikes/fixtures/jellyfin-cache:/cache" \
  -v "$PWD/spikes/fixtures/media:/media:ro" docker.io/jellyfin/jellyfin:latest
python3 spikes/fixtures/jellyfin_setup.py     # wizard, library, token -> spikes/fixtures/server.json

# macOS video
cargo build --release --manifest-path spikes/Cargo.toml
SPIKE_URL="$(python3 spikes/fixtures/stream_url.py hdr)" \
SPIKE_HTTP_HEADER="$(python3 spikes/fixtures/stream_url.py --header)" \
  spikes/target/release/video --auto

# state model
spikes/target/release/grid                    # also: --cards-only, --no-cache

# web
(cd spikes/web && npm install && npx playwright install chromium firefox webkit && ./build.sh)
python3 -m http.server 8787 --bind 127.0.0.1 --directory spikes/web/dist &
bash spikes/web/run-matrix.sh /tmp/blitfin-web-shots
```

Linux, in a throwaway container so the host is left unchanged (`$WORK` is a scratch directory
holding `src/` with this repository's `spikes/` and `rust-toolchain.toml`, and `media/`):

```sh
podman run -d --name blitfin-spike --network host --security-opt label=disable --device /dev/dri \
  -e RUSTUP_HOME=/work/rustup -e CARGO_HOME=/work/cargo -v "$WORK:/work" \
  docker.io/library/archlinux:latest sleep infinity      # NVIDIA: add --device nvidia.com/gpu=all
podman exec blitfin-spike pacman -Syu --noconfirm --needed base-devel rustup git pkgconf cmake clang \
  mpv wayland wayland-protocols libxkbcommon libxkbcommon-x11 libxcb libx11 mesa libglvnd \
  vulkan-icd-loader vulkan-headers libva fontconfig freetype2 alsa-lib openssl ttf-dejavu \
  sway grim xorg-xwayland                                 # Intel: add vulkan-intel intel-media-driver
podman exec blitfin-spike rustup default 1.100.0
podman exec -w /work/src/spikes blitfin-spike cargo build --release --bin video

# sway.conf: output HEADLESS-1 resolution 1920x1080 / default_border none /
#            for_window [title=".*"] floating enable / xwayland enable
podman exec blitfin-spike sh -c 'cp /usr/bin/sway /usr/local/bin/sway-nocap; mkdir -p -m 700 /tmp/xdg'
podman exec -d -e XDG_RUNTIME_DIR=/tmp/xdg -e WLR_BACKENDS=headless -e WLR_LIBINPUT_NO_DEVICES=1 \
  -e WLR_RENDER_DRM_DEVICE=/dev/dri/renderD128 blitfin-spike sway-nocap -c /work/sway.conf
podman exec -e XDG_RUNTIME_DIR=/tmp/xdg -e WAYLAND_DISPLAY=wayland-1 -e SPIKE_URL=/work/media/clip.mp4 \
  blitfin-spike /work/src/spikes/target/release/video --auto --shots /work/shots
# X11 instead: drop WAYLAND_DISPLAY and set DISPLAY to sway's Xwayland (see /tmp/.X11-unix)
podman rm -f blitfin-spike && podman rmi docker.io/library/archlinux:latest
```

`sway` is copied because its file capabilities stop it from starting in a rootless container.
