//! The desktop app. So far it is one window that plays one thing, a file or address given on
//! the command line or an item found on a Jellyfin server, through the pieces the full app is
//! built from: the Jellyfin client, the playback session, the mpv player and its video view.
//! See `args::USAGE`.

#[cfg(not(target_arch = "wasm32"))]
mod args;
#[cfg(not(target_arch = "wasm32"))]
mod logging;
#[cfg(not(target_arch = "wasm32"))]
mod paths;
#[cfg(not(target_arch = "wasm32"))]
mod server;
#[cfg(not(target_arch = "wasm32"))]
mod window;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    logging::start(std::env::var("BLITFIN_LOG").ok().as_deref());
    let password = std::env::var("BLITFIN_PASSWORD").ok();
    match args::Args::parse(std::env::args().skip(1), password) {
        Ok(args) => {
            window::run(args);
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n{}", args::USAGE);
            std::process::ExitCode::from(2)
        }
    }
}
