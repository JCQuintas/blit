//! What the app needs from the operating system or the browser, behind interfaces that both can
//! implement. So far: storage, keeping the display awake, the system's place for what
//! plays, and which disks there are.

#[cfg(not(target_arch = "wasm32"))]
pub mod disks;
#[cfg(target_arch = "wasm32")]
mod js;
pub mod now_playing;
pub mod storage;
pub mod wake;
