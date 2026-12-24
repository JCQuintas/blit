# 0003: Web video presentation

Status: accepted (2026-11-29), tested. **No GPUI patch is needed since the pin moved to `e442ac5b`
on 2026-12-02**; the plan §7 stop condition for web is closed. Settles D4 for web: GPUI controls
over the video.

## Context

On web the plan puts a `<video>` element under a transparent GPUI canvas. That needs GPUI to honor
`WindowBackgroundAppearance::Transparent` on its web platform.

At the first pin (`1ee5d079`) it did not, on its preferred renderer:

- `WebWindow::set_background_appearance` was an empty function.
- The pinned wgpu reported only `Opaque` for the browser WebGPU backend, so the canvas stayed
  `alphaMode: "opaque"` even when asked.
- The WebGL2 path showed the page through anyway, because wgpu creates that context with the
  default `alpha: true`. An accident of defaults, not a supported behavior.

The spike worked around it with a 28-line local patch. The user reported it upstream
(zed-industries/zed#67602, 2026-11-29) and Zed fixed it the next day in zed-industries/zed#67631:
`set_background_appearance` now reaches the renderer, and wgpu is bumped to a rev that reports
`PreMultiplied` (gfx-rs/wgpu#10507, also in wgpu 30.0.2).

## Decision

- **GPUI over video on web**, as planned: the `<video>` is inserted as the first child of `<body>`,
  GPUI's canvas is restyled to `position: fixed` above it, the window is opened with
  `WindowBackgroundAppearance::Transparent`, and the root view paints no background.
- **WebGPU is the primary renderer** (user direction, 2026-11-29). WebGL2 stays as GPUI's automatic
  fallback and is not a target we tune for.
- **Use upstream GPUI unpatched**, at a rev that includes zed#67631 (ADR 0001).
- **Single-threaded `gpui_web`** (`gpui_platform` with `default-features = false`). It builds on
  stable Rust and the page needs no cross-origin isolation. The multithreaded default needs nightly
  features, `build-std` and COOP/COEP headers, which would constrain hosting behind a reverse proxy.
- **Fullscreen goes through `document.documentElement.requestFullscreen()`.** GPUI's
  `Window::toggle_fullscreen` fullscreens only the canvas, which hides the video.
- **HLS**: native where `canPlayType("application/vnd.apple.mpegurl")` is non-empty (WebKit, and
  the Chrome/Chromium 157–159 builds tested), hls.js over MSE otherwise (Firefox).

## Evidence

`spikes/web/`, Playwright on Chromium 159, Firefox 159, WebKit 27.2, plus Google Chrome. Results and
numbers are in `docs/spike/step0-report.md`.

- At `1ee5d079` unpatched: WebGPU canvas `alphaMode: "opaque"`, page hidden, in all three engines.
- At `e442ac5b` unpatched: `"premultiplied"` in Chromium, Firefox (headed) and WebKit, and the full
  player matrix passes: playback, GPUI pause and seek, page fullscreen, hls.js and native HLS.

## Consequences

- `VideoSurface` gets a DOM-element variant, and `player-html` owns creating and placing the
  `<video>` element.
- **Fonts.** The web text system starts empty; the app must register TTF bytes before opening the
  window. With only Latin fonts bundled, other scripts render as tofu. Jellyfin libraries have
  non-Latin titles, so the product needs `CanvasFontFallback::EmojiAndCjk` or shipped/lazy-loaded
  fonts. Fonts also count against the bundle budget.
- **Bundle size baseline**: 2.99 MB gzipped for a minimal player with one font. `wasm-opt` and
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
- The text-input check used GPUI's own `examples/input.rs` and ran only at the first pin; the setup
  for it left the repository with the local patch (see commit `3f34c21`).
- Jellyfin's default CORS policy allows any origin, so the bundle can be hosted on another origin
  without server configuration. Same-origin hosting stays the recommendation.
