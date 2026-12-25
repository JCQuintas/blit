//! Low-level Jellyfin client and models, generated from the server's OpenAPI spec
//! (`spec/jellyfin-12.4.0.json`) for the operations listed in `spec/operations.txt`.
//!
//! Nothing here is written by hand. The app uses the `jellyfin` crate, which wraps this one.
//! To regenerate, from the repository root: `cargo run --manifest-path tools/codegen/Cargo.toml`.

// Generated code is not held to the workspace's lints. A text that the spec says is at least
// nothing long is checked for that (`unused_comparisons`).
#[allow(
    clippy::all,
    clippy::unwrap_used,
    clippy::expect_used,
    unused,
    unused_comparisons
)]
#[rustfmt::skip]
mod generated;

pub use generated::*;
