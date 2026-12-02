# 0001: GPUI pin, toolchain and build prerequisites

Status: accepted (2026-11-29), pin moved 2026-12-02. Implements plan decision D1.

## Context

GPUI is pre-1.0 and lives in the `zed-industries/zed` repository. At the current head it is split
into `gpui` plus per-platform crates (`gpui_macos`, `gpui_linux`, `gpui_windows`, `gpui_web`,
`gpui_wgpu`, `gpui_apple`), selected by `gpui_platform`. All are Apache-2.0.

## Decision

- Pin GPUI to zed rev `e442ac5b7dd64dba7b898dcce325ec5ef79b0d11` (2026-11-30) on every target,
  as a plain git dependency. It is the first rev with transparent windows on the web (ADR 0003).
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
  `khronos-egl`. The spikes ran without them on macOS, Linux and web. The product workspace should
  still copy them, so we test what zed tests.
- `rustup` resolves the toolchain from the working directory, not from `--manifest-path`. Building
  from outside the repository picks the wrong compiler.
- No GPUI patch or fork is carried for any tested target.

## Pin history

| Rev | Date | What ran against it |
|---|---|---|
| `1ee5d079` | 2026-11-28 | All spikes: macOS, Linux (Wayland, X11), web with a local patch |
| `e442ac5b` | 2026-11-30 | macOS and web re-run, both unchanged, web without any patch. **Linux was not re-run.** |

The two revs are 21 commits apart and use the same toolchain.
