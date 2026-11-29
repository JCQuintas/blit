# Draft: bug report for zed-industries/zed

Before posting:

- **Rewrite it in your own words.** Zed's contribution guide asks that communication with
  maintainers come from the contributor, not from a model, and that any LLM-produced context you do
  share is quoted and disclosed as such. This draft was written by Claude from the test results in
  this repository; treat it as raw material.
- Blank issues are disabled, so it has to go through the "Report a bug" form. The headings below
  are that form's required fields. The log, settings and keymap fields do not apply; leave them empty.
- If maintainers see this as a feature request rather than a bug, the same content fits the
  Discussions "Feature request" form.
- Attach the three images from `docs/upstream/img/` by dragging them into the form.
- Everything stated here was checked on `main` at `9fa23a0cf0` (2026-11-29). Re-check the line
  references if `main` has moved.

---

**Title:** gpui_web: `WindowBackgroundAppearance::Transparent` is ignored, WebGPU canvas is always opaque

### Reproduction steps

This is about GPUI's web platform, not the editor.

1. Check out zed at `9fa23a0cf0` and add a fixture to `crates/gpui_web/examples/hello_web` that
   opens a window with a transparent background and paints nothing:

   ```rust
   struct Unpainted;

   impl Render for Unpainted {
       fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
           div().size_full()
       }
   }

   #[wasm_bindgen]
   pub fn open_transparent_window() {
       let handle = gpui_platform::application().run_embedded(|cx: &mut App| {
           cx.open_window(
               WindowOptions {
                   window_background: WindowBackgroundAppearance::Transparent,
                   ..Default::default()
               },
               |_, cx| cx.new(|_| Unpainted),
           )
           .expect("failed to open window");
       });
       APPLICATION.with(|cell| *cell.borrow_mut() = Some(handle));
   }
   ```

2. Build and serve the gallery with Trunk, open it in a browser with WebGPU, import the fixture
   and call `open_transparent_window()`.
3. In the console:
   `document.querySelector("canvas").getContext("webgpu").getConfiguration().alphaMode`

### Current vs. Expected behavior

**Current.** On the WebGPU backend the canvas stays opaque. The expression in step 3 returns
`"opaque"`, and whatever the page has behind the canvas is hidden. Same result in Chromium 159,
Firefox 159 and WebKit 27.2.

[attach `before-webgpu.png`: a striped page background hidden behind a black canvas]

On the WebGL2 backend (`WebBackendPreference::WebGl`) the same app does show the page through the
canvas, so the two backends disagree:

[attach `before-webgl2.png`: the same page, stripes visible around the GPUI content]

**Expected.** A window opened with `WindowBackgroundAppearance::Transparent` lets what is behind it
show wherever GPUI paints nothing, as on the native platforms. On WebGPU that means a canvas
configured with `alphaMode: "premultiplied"`.

[attach `after-webgpu.png`: stripes visible on WebGPU with the fix below]

**Cause, as far as I could trace it.**

- `crates/gpui_web/src/window.rs`: `set_background_appearance` has an empty body,
  `background_appearance` always returns `Opaque`, and the surface is created with
  `transparent: false`. `Window` applies `WindowOptions::window_background` through
  `set_background_appearance` right after the platform window opens, so on web the option is dropped.
- `crates/gpui_wgpu/src/wgpu_renderer.rs` picks the transparent alpha mode from the surface
  capabilities. The pinned wgpu rev (`cddb2f5d`) reports only `Opaque` for the browser WebGPU
  backend, so even with the first point fixed the canvas stays opaque. wgpu changed that in
  gfx-rs/wgpu#10507 (`40f4aac8a`, 2026-09-30).
- WebGL2 works only because wgpu creates that context with the default `alpha: true`.

**Possible fix.** Implement `set_background_appearance` in `gpui_web` by storing the value and
calling the existing `WgpuRenderer::update_transparency` (about 12 lines). For WebGPU, either bump
the wgpu pin past `40f4aac8a` or have the renderer request `PreMultiplied` on the `BrowserWebGpu`
backend until then. I have both changes and a `test_transparent.mjs` in the style of the existing
`hello_web` tests, and can open a PR if this is wanted.

With the fix applied on `9fa23a0cf0`: the new test passes and fails without it; `test_queue.mjs`
and `test_canvas_fallback.mjs` still pass; `cargo fmt --check` is clean for both crates; the CI
`check_wasm` command passes; `cargo test -p gpui_wgpu` passes.

### Zed version and system specs

```
Zed: main at 9fa23a0cf0d173f29afc19998b029855ba298326 (GPUI web platform, not the editor)
Rust: 1.100.0
OS: macOS 27.2
Architecture: aarch64
Browsers: Google Chrome 158, Chromium 159, Firefox 159, WebKit 27.2 (Playwright build)
```
