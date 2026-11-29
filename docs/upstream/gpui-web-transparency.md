# Upstreaming notes: transparent windows on GPUI's web platform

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

Not done, and likely to be asked for:

- A test inside the zed repo. `crates/gpui_web/examples/hello_web` has browser-driven test scripts
  (`test_*.mjs`); a transparency check could follow that pattern.
- A run of Zed's own checks (`./script/clippy`, the gpui_web example gallery) on the patched tree.
  We built and ran only our own app against it.
- The multithreaded `gpui_web` configuration. Only single-threaded was run.
