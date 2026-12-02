//! Jellyfin client for the app: the small, typed surface the rest of the workspace uses.
//!
//! Requests and wire models come from the generated `jellyfin-api` crate; this crate decides what
//! is asked, maps answers into `domain` types, and keeps the generated types from leaking out.
//! Everything is `async` over `reqwest`, which is `fetch` in the browser: nothing here depends on
//! a particular runtime.

mod client;
mod error;
mod identity;
mod items;

pub use client::{Jellyfin, ServerInfo, Session};
pub use error::{Error, Result};
pub use identity::ClientIdentity;
pub use items::{ItemQuery, SortBy};
