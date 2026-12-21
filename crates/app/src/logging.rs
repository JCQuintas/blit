//! Where the program's own remarks go: standard error, and in a browser its console.
//!
//! `BLITFIN_LOG` names how much: `error`, `warn` (the default), `info`, `debug` or `trace`.
//! Nothing that is logged may contain an access token; whoever logs an address strips it first.

use std::sync::LazyLock;
use web_time::Instant;

static STARTED: LazyLock<Instant> = LazyLock::new(Instant::now);

struct StandardError;

impl log::Log for StandardError {
    fn enabled(&self, metadata: &log::Metadata) -> bool {
        metadata.level() <= log::max_level()
    }

    fn log(&self, record: &log::Record) {
        if self.enabled(record.metadata()) {
            // Seconds since the program started, which is what matters when reading playback.
            let at = STARTED.elapsed().as_secs_f64();
            eprintln!(
                "{at:9.3} {:<5} {}: {}",
                record.level(),
                record.target(),
                record.args()
            );
        }
    }

    fn flush(&self) {}
}

/// Starts logging at the level named, or at `warn` when it names none.
pub fn start(level: Option<&str>) {
    // A browser has no standard error. GPUI's logger writes to the console, and has a panic
    // say what it was there; it takes the level after that.
    #[cfg(target_arch = "wasm32")]
    gpui_platform::web_init();
    // A program with a window is given no console on Windows (`windows_subsystem`, in each
    // program's first lines). Run from one, it asks for that one, to say things to. It has
    // none to ask for when started from the desktop, and has one already when built to
    // have it: either way this changes nothing.
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        // SAFETY: takes no pointer and leaves the process as it was when it fails.
        let _ = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
    }
    LazyLock::force(&STARTED);
    let level = level
        .and_then(|level| level.parse().ok())
        .unwrap_or(log::LevelFilter::Warn);
    // Fails only when a logger is installed already, and then that one stays in charge.
    let _ = log::set_logger(&StandardError);
    log::set_max_level(level);
}
