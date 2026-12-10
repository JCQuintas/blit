//! Keeping the display awake, checked against what the system itself says is keeping it awake.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use platform::wake::KeepAwake;

/// What `pmset` lists as keeping this machine awake.
#[cfg(target_os = "macos")]
fn assertions() -> String {
    let listed = std::process::Command::new("pmset")
        .args(["-g", "assertions"])
        .output()
        .expect("pmset");
    String::from_utf8_lossy(&listed.stdout).into_owned()
}

#[cfg(target_os = "macos")]
#[test]
fn the_system_lists_it_for_as_long_as_it_lives() {
    // A label nothing else on the machine uses.
    let reason = format!("blitfin wake test {}", std::process::id());
    assert!(!assertions().contains(&reason));

    let awake = KeepAwake::new(&reason);
    assert!(awake.holds());
    let listed = assertions();
    let ours: Vec<&str> = listed
        .lines()
        .filter(|line| line.contains(&reason))
        .collect();
    assert!(!ours.is_empty(), "{listed}");
    // It is the display that is kept on, not only the machine.
    assert!(
        ours.iter()
            .any(|line| line.contains("PreventUserIdleDisplaySleep")),
        "{ours:?}"
    );

    drop(awake);
    assert!(!assertions().contains(&reason));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn elsewhere_it_holds_nothing_and_says_so() {
    assert!(!KeepAwake::new("watching").holds());
}
