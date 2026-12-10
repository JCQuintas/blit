//! What the app needs from the operating system or the browser, behind interfaces that both can
//! implement. So far: storage, keeping the display awake, and the system's place for what
//! plays.

pub mod now_playing;
pub mod storage;
pub mod wake;
