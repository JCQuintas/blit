//! What Blit and Blitfin are both made of: the player window, game controllers, the scripted
//! check and logging.
//!
//! A program brings a [`Source`], which says where the things it plays come from, and calls
//! [`run`]. Nothing in here knows about any server (docs/decisions/0016).

pub mod field;
mod icons;
mod keys;
pub mod legend;
pub mod logging;
mod on_top;
pub mod pad;
pub mod parts;
mod picture;
pub mod scrollbar;
mod seek_bar;
pub mod settings;
mod shot;
pub mod size;
pub mod sound;
mod source;
pub mod subtitles;
pub mod theme;
pub mod tracks;
mod wheel;
mod window;

pub use icons::{Icon, turning};
pub use picture::{passes_sound, toggle_fullscreen};
pub use shot::screenshot;
pub use source::{Drawn, Located, Numbered, Opened, Pending, Previews, Quality, Source};
pub use window::{
    Back, Check, Company, Finished, GroupWish, PlayerOptions, PlayerView, Request, Step, menu_bar,
    opened, run,
};
