//! Blitfin: the Jellyfin client. It signs in to a server (the one of last time, or one asked
//! for in a form), shows what the server has as grids of pictures, and plays what is picked
//! in Blit's player. See `args::USAGE`.
//!
//! `BLITFIN_LOG` sets how much it says on standard error (`warn` by default).

#[cfg(not(target_arch = "wasm32"))]
mod args;
#[cfg(not(target_arch = "wasm32"))]
mod browse;
#[cfg(not(target_arch = "wasm32"))]
mod keyboard;
#[cfg(not(target_arch = "wasm32"))]
mod nearby;
#[cfg(not(target_arch = "wasm32"))]
mod paths;
#[cfg(not(target_arch = "wasm32"))]
mod remote;
#[cfg(not(target_arch = "wasm32"))]
mod root;
#[cfg(not(target_arch = "wasm32"))]
mod server;
#[cfg(not(target_arch = "wasm32"))]
mod sign_in;
#[cfg(not(target_arch = "wasm32"))]
mod tracks;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    app::logging::start(std::env::var("BLITFIN_LOG").ok().as_deref());
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let password = std::env::var("BLITFIN_PASSWORD").ok();
    let parsed = app::Check::take(&mut args)
        .and_then(|check| Ok((args::ServerArgs::parse(&args, password)?, check)));
    match parsed {
        Ok((server, check)) => {
            app::run("Blitfin", move |window, cx| {
                root::Root::new(server, check, window, cx)
            });
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n{}", args::USAGE);
            std::process::ExitCode::from(2)
        }
    }
}
