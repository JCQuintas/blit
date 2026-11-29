# Step 0 spike report

Date: 2026-11-29. Machine: Apple M3 Pro, macOS 27.2, one LG UltraFine display (3840×1620 pt at 2x,
120 Hz, no HDR/EDR). Scope: PLAN.md §7.

## Summary

| Target | Status | Overlay strategy | GPUI patch needed |
|---|---|---|---|
| macOS | **Works** (tested) | GPUI over video | No |
| Web: Chromium, Firefox, WebKit | **Works with a patch** (tested) | GPUI over video | **Yes**, 28 lines, for the WebGPU path |
| Windows | Not tested (no hardware) | Proposed: GPUI over video | Probably a 1-line patch |
| Linux Wayland | Not tested (no hardware) | Proposed: GPUI over video | Not expected |
| Linux X11 | Not tested (no hardware) | Proposed: mpv OSD fallback | Not for the fallback |

Two things in the plan's stop-and-report list came up:

1. **Web needs patched GPUI** for the WebGPU path ([ADR 0003](../decisions/0003-web-video-presentation.md)).
   Upstream `gpui_web` ignores `WindowBackgroundAppearance`, and the WebGPU canvas stays opaque.
2. **Wayland subsurface layering** looks achievable with the handles GPUI exposes, from reading the
   source, but nothing was run ([ADR 0006](../decisions/0006-linux-video-presentation.md)).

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
| Google Chrome 158, headed | WebGPU | Pass except fullscreen | – | – | – |
| Google Chrome 157, the user's own, via extension | WebGPU | Renders correctly; fullscreen rejected | – | – | – |

- **Chrome fullscreen is unverified.** Headed Chrome rejects `requestFullscreen` from
  automation-driven clicks ("not granted"), even from a plain DOM handler with no GPUI involved.
  It needs one manual click to confirm. Headless Chromium, headed Firefox and WebKit accept it.
- **Safari itself was not driven**, only Playwright's WebKit build.
- **Text input** used GPUI's own `examples/input.rs`, unmodified. Typed text lands in the field.
  Composition was tested with synthetic events only, not a real IME.
- **Non-Latin text renders as tofu** with the bundled fonts (see the ADR).

![Text typed into a GPUI text field in WebKit; the composed character has no glyph](img/web-webkit-text-input.png)

Size and startup (release, `opt-level = "s"`, LTO, no `wasm-opt`):

| | Value |
|---|---|
| `player_bg.wasm` | 9.57 MB raw, **2.98 MB gzipped** |
| `input_bg.wasm` (upstream example) | 11.07 MB raw, 3.65 MB gzipped |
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
