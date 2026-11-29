# 0003: Web video presentation

Status: accepted (2026-11-29), tested. It needs a GPUI patch (plan §7 stop condition); the user
chose to take it upstream, see "Carrying the patch". Settles D4 for web: GPUI controls over the
video.

## Context

On web the plan puts a `<video>` element under a transparent GPUI canvas. Upstream `gpui_web` at the
pinned rev cannot do that on its preferred renderer:

- `WebWindow::set_background_appearance` is an empty function, and the surface is created with
  `transparent: false`.
- Even when asked, the renderer would stay opaque: wgpu's browser WebGPU backend lists only
  `Opaque` in its surface capabilities, so GPUI's choice of a transparent alpha mode falls back to
  `Opaque`. wgpu's `configure` does honor `PreMultiplied` on WebGPU when it is passed.
- The WebGL2 path is different. wgpu creates that context with the default `alpha: true`, GPUI
  clears to transparent, and the page shows through with unpatched GPUI. That is an accident of
  defaults, not a supported behavior.

## Decision

- **GPUI over video on web**, as planned: the `<video>` is inserted as the first child of `<body>`,
  GPUI's canvas is restyled to `position: fixed` above it, the window is opened with
  `WindowBackgroundAppearance::Transparent`, and the root view paints no background.
- **WebGPU is the primary renderer** (user direction, 2026-11-29). WebGL2 stays as GPUI's automatic
  fallback and is not a target we tune for.
- **Carry `spikes/web/gpui-web-transparent.patch`** (28 changed lines in `gpui_web/src/window.rs`
  and `gpui_wgpu/src/wgpu_renderer.rs`): implement `set_background_appearance` on web, and request
  `PreMultiplied` on the WebGPU backend when the window is transparent.
- **Single-threaded `gpui_web`** (`gpui_platform` with `default-features = false`). It builds on
  stable Rust and the page needs no cross-origin isolation. The multithreaded default needs nightly,
  `build-std` and COOP/COEP headers, which would constrain hosting behind a reverse proxy.
- **Fullscreen goes through `document.documentElement.requestFullscreen()`.** GPUI's
  `Window::toggle_fullscreen` fullscreens only the canvas, which hides the video.
- **HLS**: native where `canPlayType("application/vnd.apple.mpegurl")` is non-empty (WebKit, and
  the Chrome/Chromium 157–159 builds tested), hls.js over MSE otherwise (Firefox).

## Carrying the patch

The user's direction (2026-11-29) is to take the change upstream.

- **Upstream state on 2026-11-29.** Zed `main` still has the empty `set_background_appearance` on
  web. wgpu fixed its side on 2026-09-30 (`40f4aac8a`, "add PreMultiplied to alpha_modes"); Zed pins
  a wgpu rev from 2026-09-15. Once Zed's wgpu pin includes that fix, the `gpui_wgpu` hunk of our
  patch is unnecessary and only the 12-line `gpui_web/src/window.rs` part remains.
- **Who submits.** Zed's contribution guide does not accept contributions from autonomous agents
  and asks that PR descriptions and replies be written by the contributor. For features without a
  staff-confirmed issue it asks for a GitHub Discussion first. So the change has to be submitted by
  the user in their own words; `docs/upstream/gpui-web-transparency.md` holds the facts, the patch
  and the test evidence for that.
- **Until it lands** the web build needs the patched sources: the spike copies the pinned crates
  and applies the patch (`spikes/web/prepare-gpui.sh`). The product needs one git source for all
  GPUI crates, which means a fork carrying the patch on the pinned rev. Creating that fork is the
  user's call.
- Shipping web on WebGL2 only would need no patch. Rejected: WebGPU is the primary renderer, and
  the WebGL2 behavior is an accident of defaults.

## Evidence

`spikes/web/`, Playwright on Chromium 159, Firefox 159, WebKit 27.2, plus Google Chrome. Results and
numbers are in `docs/spike/step0-report.md`. Before the patch the WebGPU canvas reported
`alphaMode: "opaque"` and the video area was black; after it, `"premultiplied"` and the video shows.

## Consequences

- `VideoSurface` gets a DOM-element variant, and `player-html` owns creating and placing the
  `<video>` element.
- **Fonts.** The web text system starts empty; the app must register TTF bytes before opening the
  window. With only Latin fonts bundled, other scripts render as tofu. Jellyfin libraries have
  non-Latin titles, so the product needs `CanvasFontFallback::EmojiAndCjk` or shipped/lazy-loaded
  fonts. Fonts also count against the bundle budget.
- **Bundle size baseline**: 2.98 MB gzipped for a minimal player with one font. `wasm-opt` and
  Brotli were not tried.
- **DOM details to respect**: GPUI sets the cursor style on `<body>`, not on the canvas, and
  `Window::resize` rewrites the canvas's inline width and height.
- **HTTP on web**: `reqwest_client` is not wasm-capable; GPUI ships `gpui_web::FetchHttpClient`.
  This matters for D11 and for GPUI's `img` element, which fetches through `cx.http_client()`.
- **Testing**: Playwright must not emulate a 1x viewport on a 2x display when running headed. GPUI
  then lays out at half size, because `devicePixelRatio` and the device-pixel sizes it observes
  disagree. Headless Firefox falls back to WebGL2; headed Firefox uses WebGPU.
- **Fullscreen in real Chrome** was confirmed by hand by the user (video and controls both show).
  Automation could not check it: headed Chrome rejects automation-driven fullscreen requests even
  from a plain DOM handler.
- **Unverified**: Safari itself (only Playwright's WebKit ran), a real IME.
- Jellyfin's default CORS policy allows any origin, so the bundle can be hosted on another origin
  without server configuration. Same-origin hosting stays the recommendation.
