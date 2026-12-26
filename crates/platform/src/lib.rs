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

/// Somebody went back from where nothing is before: Blitfin's home, its form to sign in.
/// A page shown inside an app tells the app, which leaves (docs/decisions/0080: the app
/// puts `blitfinApp` on the page's window). A page in a browser has no such thing, and a
/// program with a window of its own is not left by going back: both do nothing.
pub fn leave() {
    #[cfg(target_arch = "wasm32")]
    if let Some(app) = web_sys::window().and_then(|window| js::part(&window, "blitfinApp")) {
        js::call(&app, "leave", &[]);
    }
}

/// Whether how loud things are is the device's own to set, with keys of its own for it:
/// in that app, on a phone or a television. What is steered there may be a remote
/// control, which has its arrows, one button to accept and one to go back, and no other
/// (docs/decisions/0081): its arrows are not spent on the volume.
pub fn own_volume() -> bool {
    #[cfg(target_arch = "wasm32")]
    let own = web_sys::window().is_some_and(|window| js::part(&window, "blitfinApp").is_some());
    #[cfg(not(target_arch = "wasm32"))]
    let own = false;
    own
}
