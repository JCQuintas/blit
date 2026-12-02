# Blitfin

Jellyfin client on GPUI (desktop + web).

- `PLAN.md` is the authoritative implementation plan. Read it fully before writing code.
- Decisions and deviations live in `docs/decisions/NNNN-title.md` (ADRs). Read them too: they override the plan where they say so.
- Spike reports live in `docs/spike/`.

## Layout

- `crates/`: the product workspace (root `Cargo.toml`). Before every commit, from the repository root:
  `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, and
  `cargo clippy --target wasm32-unknown-unknown -- -D warnings` for the shared crates.
- `spikes/` and `spikes/web/`: Step 0 throwaway code, each its own workspace with its own lockfile.
- Run cargo from inside the repository: `rustup` picks the toolchain from the working directory.
