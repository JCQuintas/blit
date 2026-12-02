//! The desktop app. So far it is one window that plays what it is given on the command line,
//! through the pieces the full app is built from: the playback session, the mpv player and its
//! video view.
//!
//!   blitfin <file or address> [--check <seconds>] [--shot <png>]
//!
//! `--check` plays for that long, prints what happened, and exits with 0 only if frames were
//! drawn and the position moved. `--shot` saves a picture of the window just before.

#[cfg(not(target_arch = "wasm32"))]
mod window;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    match window::Args::parse(std::env::args().skip(1)) {
        Ok(args) => {
            window::run(args);
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!(
                "{problem}\nusage: blitfin <file or address> [--check <seconds>] [--shot <png>]"
            );
            std::process::ExitCode::from(2)
        }
    }
}
