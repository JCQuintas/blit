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
- `tools/codegen`: regenerates `crates/jellyfin-api` from the checked-in OpenAPI spec
  (`cargo run --manifest-path tools/codegen/Cargo.toml`). Its own workspace too.
- Run cargo from inside the repository: `rustup` picks the toolchain from the working directory.

## Run

- libmpv has to be installed (`brew install mpv`; `libmpv-dev` on Debian and Ubuntu).
- `cargo run -p app -- <file or address>` opens a window and plays it. Video output exists for
  macOS so far. `--check 5 --shot out.png` plays for five seconds without sound, prints what
  happened, saves a picture of the window, and exits with 0 only if the picture moved.
- `--server <address> --user <name>` plays from a Jellyfin server, with the password in
  `BLITFIN_PASSWORD`. `BLITFIN_LOG=debug` makes it say more on standard error (default `warn`).
  Settings live under the identifier `dev.jcquintas.blit`; `BLITFIN_CONFIG_DIR` moves them.
- `BLITFIN_TEST_SERVER=http://127.0.0.1:8096 cargo test -p jellyfin --test live` runs the Jellyfin
  client against the disposable server from `spikes/fixtures`.
- Logging goes through the `log` crate. Never log an address with its query or a header: both
  can carry an access token.
