//! A player over the browser's `<video>` element (PLAN.md §5.6, docs/decisions/0055).
//!
//! The element exists only in a browser, so [`HtmlPlayer`] does only on wasm. What a browser's
//! answers about formats come to ([`capabilities`]) needs no browser, and is tested without.

#[cfg(target_arch = "wasm32")]
mod element;
mod formats;

#[cfg(target_arch = "wasm32")]
pub use element::HtmlPlayer;
pub use formats::capabilities;
