//! What the app needs from the operating system or the browser, behind interfaces that both can
//! implement. So far: storage, keeping the display awake, the system's place for what
//! plays, which disks there are, and a browser's own way back.

pub mod back;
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

/// Whether the screen can be turned on its side from here ([`turn`]): in that app on a
/// phone, which may be held upright with its own turning switched off. The app says.
pub fn turns() -> bool {
    #[cfg(target_arch = "wasm32")]
    let turns = web_sys::window()
        .and_then(|window| js::part(&window, "blitfinApp"))
        .and_then(|app| js::call(&app, "turns", &[]))
        .is_some_and(|turns| turns.is_truthy());
    #[cfg(not(target_arch = "wasm32"))]
    let turns = false;
    turns
}

/// Turns the screen on its side, whichever way the device is held, or gives it back to
/// the device to turn as it does. Nothing where [`turns`] says no.
pub fn turn(#[cfg_attr(not(target_arch = "wasm32"), expect(unused_variables))] wide: bool) {
    #[cfg(target_arch = "wasm32")]
    if let Some(app) = web_sys::window().and_then(|window| js::part(&window, "blitfinApp")) {
        js::call(&app, "turn", &[wide.into()]);
    }
}

/// Whether a finger is the pointer: a phone or a tablet, in that app or in a browser.
/// What is there for a pointer to click because a pointer cannot do what a finger does,
/// draw a row along, is left out.
pub fn by_finger() -> bool {
    #[cfg(target_arch = "wasm32")]
    let by_finger = web_sys::window().is_some_and(|window| {
        js::call(&window, "matchMedia", &["(pointer: coarse)".into()])
            .and_then(|asked| js_sys::Reflect::get(&asked, &"matches".into()).ok())
            .is_some_and(|matches| matches.is_truthy())
    });
    #[cfg(not(target_arch = "wasm32"))]
    let by_finger = false;
    by_finger
}

/// Whether there are keys to learn: not in that app, on a phone or a television, nor in
/// a page where a finger is the pointer. Nothing there offers to say what the keys do.
pub fn keyboard() -> bool {
    !own_volume() && !by_finger()
}
