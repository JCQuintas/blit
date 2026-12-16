//! What the app needs from the operating system or the browser, behind interfaces that both can
//! implement. So far: storage, keeping the display awake, and the system's place for what
//! plays.

#[cfg(target_arch = "wasm32")]
mod js;
pub mod now_playing;
pub mod storage;
pub mod wake;
