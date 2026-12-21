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
        use windows::Win32::Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType};
        use windows::Win32::System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE,
            STD_OUTPUT_HANDLE, SetStdHandle,
        };
        // Asking for the console points both outputs at it, whatever they were. What was
        // sent to a file or to another program is put back: a scripted run is read there.
        // SAFETY: none of these takes a pointer, and a handle that is none is told apart.
        unsafe {
            let sent = [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE].map(|which| {
                let handle = GetStdHandle(which).ok();
                (
                    which,
                    handle.filter(|handle| GetFileType(*handle) != FILE_TYPE_UNKNOWN),
                )
            });
            if AttachConsole(ATTACH_PARENT_PROCESS).is_ok() {
                for (which, handle) in sent {
                    if let Some(handle) = handle {
                        let _ = SetStdHandle(which, handle);
                    }
                }
            }
        }
    }
    LazyLock::force(&STARTED);
    let level = level
        .and_then(|level| level.parse().ok())
        .unwrap_or(log::LevelFilter::Warn);
    // Fails only when a logger is installed already, and then that one stays in charge.
    let _ = log::set_logger(&StandardError);
    log::set_max_level(level);
}
