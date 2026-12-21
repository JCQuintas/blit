//! The system's place for what plays, checked against what the system itself says it has.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

/// The library that tells macOS what plays reads where the system asks to seek to out of a
/// field that is nobody's to read, by its name, and the program ends if it is not there
/// (docs/decisions/0048). This fails first, on a macOS that renamed it.
#[cfg(target_os = "macos")]
#[test]
fn the_field_that_says_where_to_seek_to_is_still_there() {
    use objc2::runtime::AnyClass;

    // The framework comes along with the library; using the entry's type keeps it linked.
    let _ = std::mem::size_of::<platform::now_playing::NowPlaying>();
    let event = AnyClass::get(c"MPChangePlaybackPositionCommandEvent")
        .expect("the class of the request to seek");
    let field = event
        .instance_variable(c"_positionTime")
        .expect("the field with the place");
    // A double, which is what is read out of it.
    assert_eq!(field.type_encoding().to_str().unwrap(), "d");
}

/// What macOS has listed for this process, as text, and its state: 1 plays, 2 is paused,
/// 3 is stopped.
#[cfg(target_os = "macos")]
fn listed() -> (String, usize) {
    use objc2::{class, msg_send, rc::Retained, runtime::AnyObject};
    use std::ffi::{CStr, c_char};

    // SAFETY: `defaultCenter` is a class method that returns the one centre;
    // `nowPlayingInfo` returns a dictionary or nil and `playbackState` an unsigned integer;
    // `description` returns a string, whose `UTF8String` is a NUL-terminated buffer that
    // lives as long as the string, which is until the end of this block.
    unsafe {
        let centre: Retained<AnyObject> = msg_send![class!(MPNowPlayingInfoCenter), defaultCenter];
        let state: usize = msg_send![&*centre, playbackState];
        let info: Option<Retained<AnyObject>> = msg_send![&*centre, nowPlayingInfo];
        let Some(info) = info else {
            return (String::new(), state);
        };
        let text: Retained<AnyObject> = msg_send![&*info, description];
        let bytes: *const c_char = msg_send![&*text, UTF8String];
        (CStr::from_ptr(bytes).to_string_lossy().into_owned(), state)
    }
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "lists this test among what plays on the machine, for a moment"]
fn the_system_has_what_it_was_told() {
    use platform::now_playing::{NowPlaying, Told};
    use std::time::Duration;

    let mut entry = NowPlaying::new(None, |_| {});
    assert!(entry.holds());
    let title = format!("blitfin test {}", std::process::id());
    let mut told = Told {
        title: title.clone(),
        duration: Some(Duration::from_secs(600)),
        position: Duration::from_secs(42),
        paused: true,
    };
    entry.tell(Some(&told));
    let (info, state) = listed();
    assert!(info.contains(&title), "{info}");
    assert!(info.contains("600") && info.contains("42"), "{info}");
    assert_eq!(state, 2, "{info}");

    // On it goes, from somewhere else.
    told.paused = false;
    told.position = Duration::from_secs(77);
    entry.tell(Some(&told));
    let (info, state) = listed();
    assert!(info.contains(&title) && info.contains("77"), "{info}");
    assert_eq!(state, 1, "{info}");

    entry.tell(None);
    assert_eq!(listed().1, 3);
    assert!(entry.holds());
}

/// The library that lists the entry panics on Windows when it is given no window.
#[cfg(target_os = "windows")]
#[test]
fn without_a_window_windows_holds_nothing() {
    use platform::now_playing::NowPlaying;

    assert!(!NowPlaying::new(None, |_| {}).holds());
}
