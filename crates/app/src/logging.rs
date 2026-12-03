//! Where the program's own remarks go: standard error, for now.
//!
//! `BLITFIN_LOG` names how much: `error`, `warn` (the default), `info`, `debug` or `trace`.
//! Nothing that is logged may contain an access token; whoever logs an address strips it first.

use std::{sync::LazyLock, time::Instant};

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
    LazyLock::force(&STARTED);
    let level = level
        .and_then(|level| level.parse().ok())
        .unwrap_or(log::LevelFilter::Warn);
    // Fails only when a logger is installed already, and then that one stays in charge.
    if log::set_logger(&StandardError).is_ok() {
        log::set_max_level(level);
    }
}
