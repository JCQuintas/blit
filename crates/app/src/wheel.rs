//! Which way a wheel was turned, as the hand did it.

/// Whether the system turns around what a wheel says before a program hears of it, so
/// that what is scrolled follows the fingers ("natural" scrolling). The volume is nothing
/// that is scrolled: it goes up with the wheel pushed away, either way.
///
/// macOS says whether it does. Elsewhere nothing says it short of the event itself, which
/// GPUI hands on without that.
// ponytail: macOS only; the others once GPUI's scroll event says whether it was turned.
#[cfg(all(target_os = "macos", not(test)))]
pub(crate) fn turned_around() -> bool {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    // SAFETY: `NSUserDefaults.standardUserDefaults` and `NSString.stringWithUTF8String:`
    // are class methods that return objects or nil, the string from a NUL-terminated
    // buffer that outlives the call. `boolForKey:` takes an `NSString` and returns a
    // `BOOL`, false where nothing is set.
    unsafe {
        let defaults: Option<Retained<AnyObject>> =
            msg_send![class!(NSUserDefaults), standardUserDefaults];
        let key: Option<Retained<AnyObject>> = msg_send![
            class!(NSString),
            stringWithUTF8String: c"com.apple.swipescrolldirection".as_ptr()
        ];
        match (defaults, key) {
            (Some(defaults), Some(key)) => msg_send![&*defaults, boolForKey: &*key],
            _ => false,
        }
    }
}

#[cfg(not(all(target_os = "macos", not(test))))]
pub(crate) fn turned_around() -> bool {
    false
}
