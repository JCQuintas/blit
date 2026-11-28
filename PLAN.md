# Jellyfin Client (GPUI — desktop + web) — Implementation Plan

> **For Claude Code:** This is the authoritative plan for this repository. Read it fully before writing code.
> Follow the decisions in §3 unless a spike result or the user explicitly overrides them; if you believe a
> decision is wrong, stop and explain why instead of silently deviating. Record every significant decision or
> deviation in `docs/decisions/NNNN-title.md` (short ADR format: context, decision, consequences).
> Never invent Jellyfin endpoints or fields — verify against the server's OpenAPI spec (§6.1).

---

## 1. Goal

A Jellyfin client from **one GPUI codebase** for **Linux, Windows, macOS and the web (WebAssembly)** that:

- Uses **GPUI** for the UI (no Chromium / WebView on desktop; a GPUI canvas on web).
- Uses **libmpv** for playback on desktop (best renderer per platform) and the browser's **`<video>` element** on web.
- Is measurably lighter than the official Jellyfin Desktop (Qt WebEngine + libmpv): lower RAM, faster startup,
  lower idle CPU, smooth scrolling of large libraries — with playback quality at least equal.
- Ships complete for video on all four targets in the first build (no "phase 2" for video features).
- Is architected so **music playback** and **SyncPlay** can be added later without refactoring core layers.

### 1.1 In scope (first build)

Login & servers · home rows · libraries · detail pages · search · collections/playlists · watched/favorite ·
full video playback (direct play first, transcode fallback, tracks, subtitles, resume, progress reporting,
media segments skip, next-up autoplay, trickplay) · remote control from other Jellyfin clients ·
OS media integration · keyboard navigation · packaging & CI for all three OSes · **web build (§5.6)
with the same features, deployable as static files** · benchmark gate.

### 1.2 Out of scope for the first build (but must be enabled by the architecture — see §5)

- **Music** (library UI, queue UI, gapless, mini-player)
- **SyncPlay**

### 1.3 Explicitly not planned

- Writing our own player on FFmpeg/libplacebo (mpv already does this better).
- Zero-copy rendering of mpv frames *into* GPUI's renderer (needs mpv core work; separate surfaces are already
  zero-copy). Revisit only if mpv gains Vulkan support in its render API **and** the `Player` trait makes the swap trivial.
- Live TV/DVR, books, comics.

---

## 2. Background facts (verified, keep in mind)

- libmpv has two embedding modes:
  1. **`wid` embedding** — mpv creates its own GPU context/swapchain inside a native child window you hand it.
     Supports `vo=gpu-next` (libplacebo; Vulkan/D3D11/Metal via MoltenVK). Works on **Windows (HWND),
     macOS (NSView), X11**. **Does not work on Wayland.**
  2. **Render API** (`mpv_render_context`, `vo=libmpv`) — mpv renders into a framebuffer you provide.
     Only **OpenGL** or **software** backends, and it uses the older `vo_gpu` renderer (`gpu-next` does not
     support the render API). On Wayland this is the only embedding method.
- GPUI renders with its own Metal/Vulkan-class backend, not OpenGL, so we cannot hand mpv a GPUI framebuffer.
- Consequence: video is presented on a **separate surface layered under a transparent region of the GPUI window**,
  composited by the OS compositor (zero-copy, can use overlay planes).

---

## 3. Key decisions

| # | Decision | Rationale |
|---|---|---|
| D1 | UI: **GPUI**, pinned to a specific git rev of `zed-industries/zed`. Upgrades are deliberate, separate commits. | Fast native UI; pre-1.0 API churn must be controlled. |
| D2 | Playback: **libmpv** behind our own `Player` trait (§4.3). No mpv types leak outside `crates/player-mpv`. | Lets us change backends (render API, audio-only, test fakes) without touching UI. |
| D3 | Video presentation per platform: **Windows/macOS/X11** → `wid` embedding with `vo=gpu-next`. **Wayland** → our own `wl_subsurface` (placed *below* the GPUI surface) + our own EGL context + mpv render API (OpenGL) drawing to that subsurface. | Only zero-copy option on each platform. Wayland loses gpu-next (uses vo_gpu) — acceptable, still high quality. Verify in spike. |
| D4 | GPUI window uses a transparent background; the video area is a transparent "hole"; controls draw on top. **Fallback** if overlay layering fails on a platform: in-player controls drawn by mpv's OSD (ASS overlay via `osd-overlay`), GPUI used for everything else. | Decided by the spike (§7), recorded as an ADR. |
| D5 | Async: shared crates are **runtime-agnostic** — they use `futures` + a small `Spawner`/`Timer` trait and never depend on tokio directly. Native: tokio runtime on a background thread, bridged to GPUI via channels + `cx.spawn`. Web: `wasm-bindgen-futures`. Never block the GPUI thread on I/O. | reqwest needs tokio on native; tokio doesn't run in the browser. Keeping shared crates runtime-agnostic makes the web target additive. |
| D6 | Jellyfin API: **generated models/clients from the server's OpenAPI spec**, wrapped by a hand-written, ergonomic `jellyfin` crate exposing only what we use. | Correctness + typed models; wrapper insulates the app from generator quirks. |
| D7 | **WebSocket connection from day one** with a message-type handler registry. | Needed now for remote control & library updates; SyncPlay later plugs in as another handler. |
| D8 | All playback mutations go through a **command bus** with a pluggable **playback authority** (§5.2). | Single seam that makes SyncPlay and remote control additive. |
| D9 | The **playback session lives at app level**, independent of any view. Video view *attaches* a surface to it. | Music (mini-player) and PiP need playback that outlives the player view. |
| D10 | Storage behind traits: `SecretStore` (native: OS keychain via `keyring`), `KvStore` (native: files in the platform config dir), `BlobCache` (native: platform cache dir). | Standard practice natively; web implementations (IndexedDB / Cache API) slot in later. |
| D12 | UI state: **GPUI entities used as fine-grained, signal-like cells** plus a thin in-house helper layer (§4.4). Core crates (`player`, `store`, `jellyfin`) stay GPUI-free and expose state via plain Rust types + change streams; `ui` adapts them into entities. No third-party signals runtime (Leptos/Dioxus signals) inside the UI. | One reactivity system, not two; core crates stay testable and wasm-portable; GPUI already tracks entity reads at view granularity. |
| D11 | Networking behind traits where the native crate isn't wasm-capable: HTTP via `reqwest` (works on both; uses `fetch` in wasm), WebSocket via a `WsTransport` trait (native: `tokio-tungstenite`; web: `web-sys::WebSocket`). | Same reason as D5. |

---

## 4. Architecture

### 4.1 Workspace layout

```
crates/
  jellyfin-api/      # generated OpenAPI models + low-level HTTP client (codegen output, do not hand-edit)
  jellyfin/          # ergonomic client: auth, items, images, playback info, sessions, websocket, device profile
  domain/            # app-level models (MediaItem, Library, QueueItem, PlaybackState…), no I/O, no UI
  player/            # Player trait, events, PlaybackController, command bus, authorities, queue, clock
  player-mpv/        # libmpv implementation of Player (wid + render-API/Wayland variants, audio-only mode)
  player-html/       # Player over HTMLVideoElement + MSE/HLS (wasm only)
  platform/          # OS/browser integration: video surface, media controls, wake/screensaver, storage, ws transport
  images/            # image fetch (sized), decode off-thread, blurhash, memory+disk cache
  store/             # app state store, persistence (settings, servers, per-series track prefs)
  ui/                # GPUI views & components, routing
  app/               # desktop binary: wiring, runtime setup, CLI flags, logging
  web/               # wasm entry point: wiring for the browser, index.html, JS interop shims (hls.js, libass-wasm)
tools/
  bench/             # benchmark harness vs Jellyfin Desktop
docs/
  decisions/         # ADRs
  spike/             # spike reports
```

Dependency direction: `app`/`web → ui → (store, player, images, platform, jellyfin) → domain`. `player` depends only on
`domain`. `player-mpv` implements `player`. Nothing depends on `ui`.

### 4.2 Threads & data flow

- **GPUI main thread:** views, input, layout.
- **Tokio runtime (background):** HTTP, WebSocket, image download, reporting.
- **mpv:** its own threads; events read on a dedicated thread → translated to `PlayerEvent` → sent to the controller.
- Controller state changes are published to UI via GPUI entities/models (observe/notify), never by polling.

### 4.3 Player abstraction (in `crates/player`)

```rust
pub trait Player: Send {
    fn load(&mut self, req: LoadRequest) -> Result<()>;          // url, start position, track selection, headers
    fn append(&mut self, req: LoadRequest) -> Result<()>;        // for gapless queue prefetch (music) & next-up
    fn set_paused(&mut self, paused: bool);
    fn seek(&mut self, target: SeekTarget);                       // absolute, precise (hr-seek)
    fn set_rate(&mut self, rate: f64);                            // REQUIRED: SyncPlay drift correction
    fn set_volume(&mut self, v: f32); fn set_muted(&mut self, m: bool);
    fn select_track(&mut self, kind: TrackKind, id: Option<TrackId>);
    fn add_external_subtitle(&mut self, url: Url, meta: SubMeta);
    fn attach_surface(&mut self, s: VideoSurface) -> Result<()>;  // optional; player works without a surface
    fn detach_surface(&mut self);
    fn stop(&mut self);
    fn snapshot(&self) -> PlayerSnapshot;                         // position + monotonic timestamp of sample
}

pub enum PlayerEvent {
    Loaded { duration, tracks }, PositionChanged { pos, at: Instant },
    Paused(bool), Buffering(bool) /* REQUIRED for SyncPlay */, Seeked, EndOfFile { reason },
    TracksChanged(..), Error(..), VideoParams(..),
}
```

Requirements:
- **No assumption that media is video.** Surface is optional; audio-only must work (`vid=no`).
- Position reports carry a **monotonic timestamp** of when they were sampled (needed for clock sync).
- `Buffering` must be reliable (mpv `paused-for-cache`, `seeking`, `core-idle`).
- A `FakePlayer` implementation exists for tests.

### 4.4 UI state model (signal-like)

GPUI's reactivity unit is the **entity** (`Entity<T>`): views read entities during `render`, mutations call
`cx.notify()`, and dependent views re-render. That is already signal-like; it is just **coarse when entities are big**.
Make it fine-grained by design:

- **Small entities for hot state.** Split state by update frequency, not by domain object. Mandatory splits:
  - `PlaybackPosition` (updates several times per second) — read only by the seek bar / time labels.
  - `PlaybackStatus` (paused, buffering, current item, tracks) — read by player chrome and the now-playing bar.
  - Per-row/per-card item state in large grids (watched/favorite) so toggling one card doesn't re-render the grid.
- **Small views as boundaries.** A frequently-updating piece of UI is its own view (`Entity<V: Render>`) so a notify
  re-renders only that subtree. Use GPUI's cached views where the pinned rev supports them, and verify in the spike
  that only the expected views re-render (instrument render counts in debug builds).
- **Helper layer (`ui::state`)**, small and boring:
  - `Signal<T>` — newtype over `Entity<T>` with `get(cx)`, `set(cx, v)` (notifies only if `PartialEq` says changed), `update(cx, f)`.
  - `Memo<T>` — derived value recomputed when its source signals notify (implemented with `cx.observe`), caching the last value and notifying downstream only on change.
  - `bind_stream(stream, cx) -> Signal<T>` — adapts a core-crate change stream (e.g. `PlayerEvent`s, store updates) into a signal on the UI thread.
  - No automatic dependency tracking beyond what GPUI does natively; dependencies are explicit `observe` calls. Keep it that way unless the spike shows it's painful.
- **Core crates expose state without GPUI:** e.g. `PlaybackController` publishes `watch`-style snapshots/events
  (runtime-agnostic, wasm-safe). This keeps `player`/`store` unit-testable without a GPUI app and makes UI state a projection, never the source of truth.
- **Async results** (API calls) land in entities via `cx.spawn` → `entity.update(cx, …)`; loading/error/data is a
  `Resource<T>` enum stored in a signal, so views render all three states uniformly.

---

## 5. Extensibility seams (music & SyncPlay must be additive)

### 5.1 Queue & session model

- `PlaybackSession` (app-level, D9) owns: `Queue`, current `Player`, `PlaybackController`, reporting task.
- `Queue` is media-agnostic: ordered `QueueItem { queue_id: Uuid, item_id: ItemId, kind: MediaKind, .. }`.
  - **`queue_id` is distinct from `item_id`** (the same item can appear twice; SyncPlay play-queues use their own
    playlist item ids).
  - Supports: replace, append, insert-next, move, remove, shuffle (with stable original order), repeat (off/one/all).
  - First build uses it for: single item, series next-up, playlists. Music will use the full feature set.
- The queue is the source of truth; `player-mpv` mirrors the next item into mpv's playlist via `append` for
  gapless (`gapless-audio`, `prefetch-playlist`). Implement this mirroring now (used for next-episode prefetch).

### 5.2 Command bus & playback authority (the SyncPlay seam)

```rust
pub enum CommandSource { LocalUi, MediaKeys, RemoteSession, SyncPlay }
pub enum PlaybackCommand { Play, Pause, TogglePause, Seek(Duration), Next, Previous, Stop,
                           SetRate(f64), SelectTrack(..), SetQueue(..), /* … */ }

pub trait PlaybackAuthority: Send {
    /// Decide what to do with a command: apply now, forward elsewhere, or reject.
    fn handle(&mut self, cmd: PlaybackCommand, src: CommandSource, ctx: &mut AuthorityCtx) -> Disposition;
    /// Hook for player events (e.g. report buffering to a group).
    fn on_player_event(&mut self, ev: &PlayerEvent, ctx: &mut AuthorityCtx);
}
```

- **Every** playback mutation (UI buttons, keyboard, media keys, remote-control WebSocket messages) is a
  `PlaybackCommand` dispatched through the controller → authority → player. **UI code never calls `Player` directly.**
- First build ships `LocalAuthority` (apply immediately).
- SyncPlay later adds `SyncPlayAuthority`: local intents become requests to the server; only server-scheduled
  commands are applied (at a server timestamp); buffering/ready reported to the group. Swapping authority must
  not require changes to UI or `player-mpv`.
- The controller must support **scheduling a command for a future instant** (`AuthorityCtx::schedule_at(Instant, cmd)`).
  Implement and unit-test this now even though only SyncPlay will use it heavily.

### 5.3 Server clock

- `ServerClock` service in `jellyfin`: estimates offset/RTT against the server time endpoint (verify exact endpoint
  in the spec — SyncPlay clients use the server UTC time endpoint), NTP-style, with periodic refresh.
- Converts server UTC timestamps ↔ local `Instant`. Built now (small), used by SyncPlay later.

### 5.4 WebSocket handler registry

- `jellyfin::ws` connects to the server socket, handles keepalive and reconnect with backoff, and dispatches by
  `MessageType` to registered handlers. Unknown types are logged and ignored.
- First build registers handlers for: remote control (`Play`, `Playstate`, `GeneralCommand` — verify names),
  library/user-data changes (invalidate caches). SyncPlay later registers its own message types.

### 5.5 Media-agnostic everything else

- **Routing / library views:** a registry keyed by library collection type (movies, tvshows, music, …).
  Unknown types fall back to a generic grid. Adding music = registering new views, not editing a match in 10 places.
- **Device profile builder** (`jellyfin::profile`): built from player capabilities, with separate video and audio
  sections. Music later only extends the audio part.
- **Media controls metadata** (`platform::media_controls`): generic `{title, subtitle(artist/series), album, artwork, duration}`.
- **Images:** support any aspect ratio (posters, thumbs, square album art).
- **Reporting:** start/progress/stop reporting is driven by session events, independent of media kind.
- **Mini-player hook:** the root layout reserves a slot for a persistent now-playing bar (unused in first build
  except possibly for video PiP/minimized state). Do not hard-code playback UI as full-screen-only.

### 5.6 Web target (in first build)

Facts (verified Nov 2026):
- GPUI has an upstream **web platform** (`gpui_web`): one document-owned canvas, **one top-level window**,
  WebGPU preferred with WebGL2 fallback. Considered alpha-quality; expect rough edges (text input, IME, accessibility).
- libmpv **does not fit the browser**: wasm ports exist (`libmpv-wasm`) but are experimental and decode in software
  on the CPU (no hardware decoding from wasm), so 4K/HEVC/HDR playback is not viable. mpv's GL is desktop GL, not WebGL.
- The browser's own `<video>` element (with Media Source Extensions / HLS) gets hardware decoding and is what
  jellyfin-web uses.

Design (web build = same app, different backends):
- **Player:** the `player-html` crate implements `Player` over an `HTMLVideoElement` (`web-sys`), using HLS via
  MSE (e.g. hls.js through JS interop) for transcoded/remuxed streams and direct URLs where the browser can play them.
  `set_rate` → `playbackRate`, `Buffering` → `waiting`/`canplay` events, so SyncPlay works unchanged.
- **Presentation:** same pattern as native — the `<video>` element sits underneath a transparent GPUI canvas in the DOM.
  `VideoSurface` must therefore be an enum with a variant per platform kind (native handle, Wayland subsurface,
  DOM element), not a raw handle type.
- **Device profile:** built from `Player` capability queries (`MediaSource.isTypeSupported` / `canPlayType` on web),
  never hard-coded to mpv's capabilities. Expect more server-side transcoding on web.
- **Subtitles:** WebVTT natively; ASS/SSA via a libass wasm renderer (the approach jellyfin-web uses) or server burn-in.
- **Single window:** don't design features that require extra top-level windows (on native, PiP/control windows are fine
  but must be optional; the Windows control-window workaround from §10 is native-only).
- **Origin/CORS:** the web build must be served same-origin as the Jellyfin server (reverse proxy or a server plugin),
  or the server must allow the origin. Document in `docs/web.md` when the target is built.
- **No OS integration on web:** media controls map to the Media Session API; screensaver inhibit maps to the Screen Wake Lock API.

First-build obligations:
- `web/` app crate (the wasm entry point) + `player-html` + web implementations of `SecretStore`, `KvStore`,
  `BlobCache` (IndexedDB / Cache API), `WsTransport` (`web-sys::WebSocket`), `Spawner`/`Timer`, media controls
  (Media Session API) and wake lock (Screen Wake Lock API), all in `platform` behind `cfg(target_arch = "wasm32")`.
- Build with `wasm-bindgen` (or trunk); output is a static bundle. Document hosting in `docs/web.md`:
  same-origin behind the user's reverse proxy (recommended), or CORS configuration on the server.
- Token storage on web: there is no OS keychain. Store the access token in IndexedDB, scoped to the origin;
  document the trade-off. Never put tokens in URLs except where Jellyfin requires an `api_key` query param for
  media/image URLs (verify per endpoint).
- Bundle size budget tracked in CI (report gzipped `.wasm` size; target to be set after the spike).
- CI builds the full web bundle and runs headless browser smoke tests (Playwright): login against a test server,
  open a library, start playback of a short HLS-transcoded clip, verify `timeupdate` advances.
- Supported browsers: current Chrome/Edge, Firefox, Safari. WebGPU where available, WebGL2 fallback (GPUI handles this).
- `player-mpv` is native-only; everything else compiles for both targets. A feature that cannot work on web
  (e.g. audio passthrough, mpv shaders) is hidden via `Player` capabilities, not via `cfg` in UI code.

### 5.7 Acceptance test for the seams (must pass in the first build)

- A test plays a queue of **audio items** through `PlaybackSession` + `FakePlayer` with no surface, including next/previous/shuffle/repeat.
- A test installs a **stub authority** that forwards commands and applies them via `schedule_at`, verifying
  the UI/command path is unchanged and that commands execute at the scheduled instant.
- A test verifies `set_rate` and `Buffering` events flow end-to-end on `FakePlayer`, and `set_rate` is honored by `MpvPlayer` (integration test, local file).

---

## 6. Feature specification (first build)

### 6.1 API & connectivity
- Codegen from `GET {server}/api-docs/openapi.json` of the **minimum supported server version** (open question Q2).
  Check the spec into the repo; regenerate with a script (`tools/codegen`).
- Auth headers per Jellyfin convention (client name, device, device id, version, token).
- Server discovery on LAN (UDP broadcast), manual URL entry, multiple servers & users, Quick Connect.

### 6.2 Browsing
- Home: Continue Watching, Next Up, Latest per library, user's library tiles.
- Library: virtualized grid, sort, filters (genre, year, watched, etc.), alphabet jump; remember view state.
- Detail: movie, series, season, episode; cast/crew; people pages; similar items.
- Search with debounced queries.
- Collections, playlists (view + play).
- Watched/unwatched, favorite toggles with optimistic UI.
- Images: request at displayed size × DPI, blurhash placeholders, off-thread decode, LRU memory cache + disk cache.

### 6.3 Video playback
- PlaybackInfo negotiation with our device profile; **direct play preferred**, direct stream next, transcode fallback
  with user-selectable max bitrate/quality.
- Resume from saved position; start/progress/stop reporting (progress ~every 10 s and on state changes).
- Audio/subtitle track selection, external subtitles, burned-in fallback when required; per-series remembered choices.
- Media segments: skip intro/credits (button + optional auto-skip setting).
- Next-up autoplay with countdown, prefetch via `Player::append`.
- Trickplay thumbnails on seek bar.
- Hardware decoding on by default (`hwdec=auto-safe`), HDR via gpu-next where available, audio passthrough setting.
- Fullscreen, always-on-top/PiP-style mini window where the platform allows.

### 6.4 Remote control
- Respond to remote Play/Playstate/GeneralCommand messages via the command bus (`CommandSource::RemoteSession`).
- Report session capabilities so other clients can cast to us.

### 6.5 Desktop integration
- Media controls: MPRIS (Linux), SMTC (Windows), Now Playing (macOS) — evaluate the `souvlaki` crate.
- Media keys, screensaver/sleep inhibit during playback.
- Full keyboard navigation and shortcuts; focus rings visible.

### 6.6 Packaging & CI
- CI builds and tests on Linux, Windows, macOS.
- Packages: Flatpak (Linux), MSIX or MSI (Windows), signed/notarized `.dmg` (macOS; signing secrets via CI secrets).
- libmpv sourcing per platform documented in `docs/building.md`.
- Web: versioned static bundle (`.wasm`, JS glue, `index.html`, assets) published as a CI artifact/release asset.

### 6.7 Benchmark gate (`tools/bench`)
- Same media files (1080p SDR H.264, 4K HDR HEVC, high-bitrate AV1), same machine:
  RSS (idle, browsing, playing), idle CPU, startup to interactive, dropped/delayed frames (mpv stats), library scroll frame times.
- Compared against official Jellyfin Desktop. Target: ≤50% RSS while browsing, equal or fewer dropped frames.
  Results written to `docs/bench/`.
- Web: compare against jellyfin-web in the same browser (tab memory, time-to-interactive, scroll frame times).
  Informational only — no pass/fail target until the spike sets a baseline.

---

## 7. Step 0 — Spike (do first; it decides D3/D4)

Separate `spikes/` crate. Goal: prove video presentation + overlay on **every** target platform.

For each of: **Linux Wayland, Linux X11, Windows, macOS, Web (Chrome, Firefox, Safari)**
1. GPUI window with transparent background; obtain native handles (raw-window-handle).
2. Embed video per D3 (wid + gpu-next; Wayland: own subsurface + EGL + render API).
3. Play a 4K HDR file from a Jellyfin server URL with hwdec.
4. Draw GPUI controls over the video region.
5. Test: resize, fullscreen toggle, move between monitors with different DPI, minimize/restore, HDR display if available.
6. Record: works / works-with-caveats / fails; dropped frames; any flicker during resize.

State spike item (any one platform): build a library grid of 5,000 cards plus a playing seek bar; confirm with render
counters that a position tick re-renders only the seek-bar view and a watched toggle re-renders only one card.
Record the result in an ADR confirming or adjusting D12.

Web-specific spike items: GPUI canvas with transparent background over a `<video>` element; pointer events reach
GPUI controls while video plays; fullscreen of the container (canvas + video together); HLS playback via MSE;
text input/IME in a GPUI text field (login form); initial `.wasm` size and time-to-interactive.

**Exit criteria:** an ADR per platform choosing overlay strategy (GPUI-over-video or mpv-OSD fallback) and
documenting any GPUI patches needed. **Stop and report to the user** if any platform needs a GPUI fork to work
at all, or if Wayland subsurface layering is not achievable with GPUI's exposed handles.

---

## 8. Work order

1. **Spike** (§7) → ADRs.
2. **Foundations:** workspace, CI on 3 OSes, logging, codegen + `jellyfin` wrapper, tokio bridge, keychain, store,
   image pipeline, `player` crate with command bus/authority/queue/clock + `FakePlayer`, `player-mpv`, WebSocket registry.
   Seam acceptance tests (§5.7) must pass here.
3. **Browsing + playback features** (§6.2–6.4), each feature verified on all three OSes as it lands.
4. **Desktop integration, packaging, benchmark gate** (§6.5–6.7).

**Definition of done:** everything in §6 works on Linux (Wayland & X11), Windows, macOS and the web (latest
Chrome, Firefox, Safari), with features unavailable on web hidden via capabilities; CI green; benchmark
results recorded; seam tests passing; `docs/` up to date.

---

## 9. Testing strategy

- Unit: queue operations, controller/authority dispatch, `schedule_at` timing (with a mock clock), device profile builder, reporting cadence.
- API: `wiremock`-based tests using recorded fixtures from a real server; one optional integration job against a
  disposable Jellyfin container in CI (Linux).
- Player: `player-mpv` integration tests on local sample files (load, seek precision, rate change, track switch, EOF, append/gapless).
- UI: GPUI test harness for key flows (login, navigate, play) with `FakePlayer` and mocked API.
- Manual matrix checklist per release in `docs/qa-checklist.md`.

---

## 10. Risks

| Risk | Mitigation |
|---|---|
| GPUI API churn / missing hooks (transparency, native handles, child surfaces) | Pin rev (D1); spike first; keep patches minimal and documented; upstream PRs where possible. |
| Wayland: no `wid`, render API only, layering via subsurface | Spike validates; fallback to mpv-OSD for controls if overlay ordering is problematic. |
| Windows child-HWND airspace (child paints over parent) | Controls in a separate transparent top-level window synced to the video rect, or mpv-OSD fallback. |
| Jellyfin API differences across server versions | Single minimum version, codegen from that spec, feature-detect newer endpoints (media segments, trickplay). |
| GPUI web platform is alpha (text input, IME, accessibility, single window) | Spike on all three browsers; keep UI patterns within what `gpui_web` supports; ADR + report to the user if a core flow (login, browse, play) can't work. |
| Browser codec support is narrower than mpv | Device profile from capability queries; rely on server HLS transcoding; show a clear "transcoding" indicator. |
| Licensing: libmpv is GPLv2+ by default (LGPLv2.1+ if built with `-Dgpl=false`) | Decide app license early (Q1); choose libmpv build accordingly. |

---

## 11. Open questions for the user (ask before Step 2 if unanswered)

- **Q1** App license (GPL vs MIT/Apache + LGPL libmpv build)?
- **Q2** Minimum supported Jellyfin server version?
- **Q3** Primary development OS (spike order)?
- **Q4** App name / bundle ids?
- **Q5** UI component library: build our own vs evaluate `gpui-component`?
- **Q6** Web hosting model: static files behind the user's reverse proxy, a Jellyfin server plugin that serves the
  bundle, or both?

---

## 12. Conventions for Claude Code

- Small, reviewable commits; one concern per PR.
- `cargo fmt`, `cargo clippy -D warnings`, tests green before every commit.
- No `unwrap()`/`expect()` outside tests and truly-impossible states (comment why).
- No blocking I/O on the GPUI thread. No mpv types outside `player-mpv`. No direct `Player` calls from `ui`.
- Verify every Jellyfin endpoint/field/message type against the checked-in OpenAPI spec or server source; if
  something isn't in the spec (e.g. WebSocket message payloads), document the source you used in code comments.
- When a plan item turns out to be wrong or impossible, write an ADR and tell the user; don't work around it silently.
