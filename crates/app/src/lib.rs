//! What Blit and Blitfin are both made of: the player window, game controllers, the scripted
//! check and logging.
//!
//! A program brings a [`Source`], which says where the things it plays come from, and calls
//! [`run`]. Nothing in here knows about any server (docs/decisions/0016).

// Desktop only. On wasm the crate is empty, so workspace-wide commands still work there.
#![cfg(not(target_arch = "wasm32"))]

mod icons;
mod keys;
pub mod logging;
mod on_top;
pub mod pad;
mod picture;
mod seek_bar;
mod shot;
mod source;
mod tracks;
mod window;

pub use icons::Icon;
pub use shot::screenshot;
pub use source::{Drawn, Located, Numbered, Opened, Pending, Previews, Quality, Source};
pub use window::{Back, Check, Finished, PlayerOptions, PlayerView, Request, Step, opened, run};
