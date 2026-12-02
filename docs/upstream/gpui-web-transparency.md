# Upstreaming notes: transparent windows on GPUI's web platform

> **Resolved upstream.** Reported as zed-industries/zed#67602 on 2026-11-29 and fixed in
> zed-industries/zed#67631 on 2026-11-30 (`e442ac5b`): `set_background_appearance` implemented on
> web, wgpu bumped past gfx-rs/wgpu#10507. Nothing below needs submitting any more. The fix patch
> this file refers to was removed from `spikes/web/` when the pin moved. Upstream added no test,
> so `gpui-web-transparent-test.patch` could still be offered; it was written against
> `9fa23a0cf0` and has not been re-checked against the fixed tree.

These are working notes for whoever submits the change to `zed-industries/zed`. They are facts and
pointers, **not text to paste**: Zed's contribution guide asks that PR descriptions and replies come
from the contributor, and it does not accept contributions from autonomous agents. Read the diff,
understand it, and describe it in your own words.

## What Zed's contribution guide asks (as of 2026-11-29)

- A human in the loop who understands the change. LLM-assisted code is welcome; LLM-written
  communication with maintainers is not.
- Features without a staff-confirmed issue: start a GitHub Discussion, not a PR or a new issue.
  Small enhancements that make an existing feature work on more platforms are listed among the PRs
  they like, which is the closest fit for this change. Your call which route to take.
- Build and test locally, attach screenshots for visual changes, cover changed behavior with tests,
  keep the PR to one thing, sign the CLA, at most three open PRs.
- The PR template wants: Summary, Testing, a self-review checklist, and a `Release Notes:` line.

## The problem

`WindowBackgroundAppearance::Transparent` does nothing on the web platform, so a page cannot show
through a GPUI canvas. Checked on `main` at `9fa23a0cf0` (2026-11-29):

- `crates/gpui_web/src/window.rs`: `set_background_appearance` has an empty body,
  `background_appearance` always returns `Opaque`, and the surface is created with
  `transparent: false`.
- GPUI applies `WindowOptions::window_background` by calling `set_background_appearance` right
  after the platform window opens, so implementing that one method is enough; nothing needs to be
  threaded through window creation.
- The renderer side already exists: `WgpuRenderer::update_transparency` rebuilds the pipelines and
  reconfigures the surface, and frames are cleared with `wgpu::Color::TRANSPARENT`.

A second, separate cause on the WebGPU backend:

- `WgpuRenderer` picks its transparent alpha mode from the surface capabilities. Zed pins wgpu at
  `cddb2f5d` (2026-09-15), whose browser WebGPU backend reports only `Opaque`, so the pick falls
  back to `Opaque` and the canvas stays `alphaMode: "opaque"`.
- wgpu fixed this on 2026-09-30 in `40f4aac8a` ("fix(webgpu): add PreMultiplied to alpha_modes",
  gfx-rs/wgpu#10507). Its `configure` already mapped `PreMultiplied` to a premultiplied canvas
  before that.

WebGL2 is not affected in practice: wgpu creates that context with the default `alpha: true`, so
the canvas already composites with alpha.

## The change

`spikes/web/gpui-web-transparent.patch` (applies cleanly to `main` at `9fa23a0cf0`):

1. `crates/gpui_web/src/window.rs`, about 12 lines: store the appearance in the window state,
   return it from `background_appearance`, and call
   `renderer.update_transparency(background != Opaque)` in `set_background_appearance`.
2. `crates/gpui_wgpu/src/wgpu_renderer.rs`, about 10 lines: on the `BrowserWebGpu` backend, use
   `PreMultiplied` as the transparent alpha mode without consulting the reported capabilities.

Part 2 is a workaround for the old wgpu pin. The alternative is bumping Zed's wgpu rev past
`40f4aac8a`, after which part 1 alone is enough. Which one maintainers prefer is worth asking.

```sh
git apply /path/to/blitfin/spikes/web/gpui-web-transparent.patch   # in a zed checkout
```

## How it was tested

A small GPUI web app (`spikes/web/src/player.rs`) opens a window with
`WindowBackgroundAppearance::Transparent`, paints no root background, and puts a `<video>` element
under the canvas. Single-threaded `gpui_web`, stable Rust 1.100.0.

| Check | Before | After |
|---|---|---|
| `canvas.getContext("webgpu").getConfiguration().alphaMode` | `"opaque"` | `"premultiplied"` |
| Page content under the canvas, WebGPU | hidden (black) | visible, GPUI content blended on top |
| Page content under the canvas, WebGL2 | visible | visible (unchanged) |

Browsers: Chromium 159, Firefox 159 (headed, WebGPU), Playwright WebKit 27.2, Google Chrome 157/158.
Screenshot after the change: `docs/spike/img/web-chromium-webgpu.png`. To reproduce, see
"Reproducing" in `docs/spike/step0-report.md`; `?opaque=1` on the spike page keeps the window
opaque for comparison.

A minimal reproduction with no video involved is `spikes/web/src/transparent.rs` (a striped page
background behind a window that paints one box). Before and after, on unpatched and patched GPUI:
`docs/upstream/img/before-webgpu.png`, `before-webgl2.png`, `after-webgpu.png`.

## Checked inside a zed tree

Done on `main` at `9fa23a0cf0` with the patch applied, in a scratch copy of the source:

| Check | Result |
|---|---|
| `cargo fmt --check -p gpui_web -p gpui_wgpu` | clean |
| Zed's CI wasm job (`check_wasm`): `cargo -Zbuild-std=std,panic_abort check --target wasm32-unknown-unknown -p gpui_platform -p cloud_api_client` with the atomics flags | passes |
| `cargo clippy -p gpui_wgpu --all-targets -- --deny warnings` (native) | clean |
| `cargo test -p gpui_wgpu` (native) | 43 passed |
| Clippy for wasm on `gpui_wgpu` and `gpui_web`, warnings denied | `gpui_wgpu` clean; `gpui_web` fails on a `redundant_clone` at `platform.rs:179`, a line the patch does not touch |
| `hello_web` gallery built with Trunk (multithreaded, shared memory, cross-origin isolated) | builds |
| Zed's `test_queue.mjs` (8 workers) and `test_canvas_fallback.mjs` against that gallery | pass |
| New `test_transparent.mjs` | passes with the fix, fails without it |

**A test for the PR** is in `gpui-web-transparent-test.patch`: a `transparent-test` fixture and a
`test_transparent.mjs` driver in the style of the existing `hello_web` tests. It opens a
transparent window and asserts the WebGPU canvas is configured `premultiplied` (or, on WebGL2,
that the context has alpha). It applies cleanly to `9fa23a0cf0`.

Still not checked:

- `test_http_client.mjs`. Its header asks for a dependency pin first; not run.
- Zed's full `./script/clippy` over the whole workspace. Only the two touched crates were linted.
- The gallery was built with the pinned stable toolchain plus `RUSTC_BOOTSTRAP=1`, the way Zed's CI
  builds wasm, not with the `nightly` channel the example's own toolchain file names.
- The new test ran in Google Chrome only (Zed's harness is Chrome-only) and got WebGPU, so its
  WebGL2 branch was not exercised there.

The `redundant_clone` failure is identical on unpatched `main` (checked). Zed's CI only runs
`cargo check` for wasm, which is probably why it is there. It is a separate matter from this change.
