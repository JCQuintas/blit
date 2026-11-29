# 0001: GPUI pin, toolchain and build prerequisites

Status: accepted (2026-11-29). Implements plan decision D1.

## Context

GPUI is pre-1.0 and lives in the `zed-industries/zed` repository. At the current head it is split
into `gpui` plus per-platform crates (`gpui_macos`, `gpui_linux`, `gpui_windows`, `gpui_web`,
`gpui_wgpu`, `gpui_apple`), selected by `gpui_platform`. All are Apache-2.0.

## Decision

- Pin GPUI to zed rev `1ee5d079e0c70319134f3579db345be210b808bb` (2026-11-28).
- Depend on `gpui` and `gpui_platform`. The entry point is `gpui_platform::application()`;
  `Application::new()` no longer exists.
- Pin the toolchain to **Rust 1.100.0** in `rust-toolchain.toml` at the repository root. That is the
  channel zed's own `rust-toolchain.toml` names; 1.98.1 fails to compile `gpui_macros`.
- Development builds on macOS enable `gpui_platform/runtime_shaders`. Release builds should
  precompile Metal shaders, which needs Xcode's Metal Toolchain component
  (`xcodebuild -downloadComponent MetalToolchain`) on the build machine.
- On web, depend on `gpui_platform` with `default-features = false` (see ADR 0003).

## Consequences

- An upgrade of the pin is a deliberate commit that also revisits the toolchain channel.
- Zed's root manifest carries `[patch.crates-io]` entries that a dependent does not inherit. Three
  touch GPUI's dependency graph: `async-task` (a waker fix), `calloop` (Linux event loop) and
  `khronos-egl`. The spikes ran without them on macOS and web. The product workspace should copy
  them before Linux work starts, so we test what zed tests.
- `rustup` resolves the toolchain from the working directory, not from `--manifest-path`. Building
  from outside the repository picks the wrong compiler.
- The web target currently needs a patched GPUI (ADR 0003), which a plain git pin cannot express.
  How the patch is carried is an open decision for the user.
