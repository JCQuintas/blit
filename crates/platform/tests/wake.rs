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

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "windows")))]
#[test]
fn elsewhere_it_holds_nothing_and_says_so() {
    assert!(!KeepAwake::new("watching").holds());
}

/// What `powercfg` lists as asked of this machine, where it may be asked: it answers
/// only somebody with an administrator's rights.
#[cfg(target_os = "windows")]
fn requests() -> Option<String> {
    let listed = std::process::Command::new("powercfg")
        .arg("/requests")
        .output()
        .expect("powercfg");
    listed
        .status
        .success()
        .then(|| String::from_utf8_lossy(&listed.stdout).into_owned())
}

#[cfg(target_os = "windows")]
#[test]
fn windows_lists_it_for_as_long_as_it_lives() {
    // A label nothing else on the machine uses.
    let reason = format!("blitfin wake test {}", std::process::id());
    let awake = KeepAwake::new(&reason);
    assert!(awake.holds());
    let Some(listed) = requests() else {
        // Not allowed to ask: that it holds is all that can be said.
        return;
    };
    assert!(listed.contains(&reason), "{listed}");
    // It is the display that is kept on: the reason stands under that heading, which
    // comes first.
    let display = listed.split("SYSTEM:").next().unwrap_or_default();
    assert!(display.contains(&reason), "{listed}");

    drop(awake);
    assert!(requests().is_some_and(|listed| !listed.contains(&reason)));
}

/// What stands in for a desktop's screen saver on a bus of the test's own.
#[cfg(target_os = "linux")]
struct Saver(std::sync::Arc<std::sync::Mutex<Vec<String>>>);

#[cfg(target_os = "linux")]
#[zbus::interface(name = "org.freedesktop.ScreenSaver")]
impl Saver {
    fn inhibit(&self, _program: &str, reason: &str) -> u32 {
        self.0.lock().unwrap().push(format!("Inhibit {reason}"));
        7
    }

    fn un_inhibit(&self, cookie: u32) {
        self.0.lock().unwrap().push(format!("UnInhibit {cookie}"));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn on_linux_the_desktop_is_asked_over_the_bus_and_told_when_it_is_over() {
    use std::{
        sync::{Arc, Mutex},
        time::{Duration, Instant},
    };
    let until = |what: &dyn Fn() -> bool| {
        let start = Instant::now();
        while !what() && start.elapsed() < Duration::from_secs(10) {
            std::thread::sleep(Duration::from_millis(20));
        }
        what()
    };

    // A bus of this test's own, which is the only one in this program to ask for one.
    let socket = std::env::temp_dir().join(format!("blitfin-wake-test-{}", std::process::id()));
    let address = format!("unix:path={}", socket.display());
    let daemon = std::process::Command::new("dbus-daemon")
        .args(["--session", "--nofork", "--address", &address])
        .spawn();
    let Ok(mut daemon) = daemon else {
        eprintln!("no dbus-daemon on this machine: not checked");
        return;
    };
    assert!(until(&|| socket.exists()), "the bus did not come up");
    // SAFETY: no other thread of this program reads or writes the environment yet; the one
    // that asks the bus is started below.
    unsafe { std::env::set_var("DBUS_SESSION_BUS_ADDRESS", &address) };

    let calls = Arc::new(Mutex::new(Vec::new()));
    let _saver = zbus::blocking::connection::Builder::address(address.as_str())
        .unwrap()
        .name("org.freedesktop.ScreenSaver")
        .unwrap()
        .serve_at("/org/freedesktop/ScreenSaver", Saver(Arc::clone(&calls)))
        .unwrap()
        .build()
        .unwrap();

    let awake = KeepAwake::new("watching");
    assert!(until(&|| awake.holds()), "nothing was held");
    assert_eq!(*calls.lock().unwrap(), ["Inhibit watching"]);
    drop(awake);
    assert!(until(&|| calls.lock().unwrap().len() == 2));
    assert_eq!(calls.lock().unwrap()[1], "UnInhibit 7");

    daemon.kill().unwrap();
    daemon.wait().unwrap();
    std::fs::remove_file(&socket).ok();
}
