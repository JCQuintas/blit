//! Blitfin: the Jellyfin client. It signs in to a server (the one of last time, or one asked
//! for in a form), shows what the server has as grids of pictures, and plays what is picked
//! in Blit's player. See `args::USAGE`.
//!
//! `BLITFIN_LOG` sets how much it says on standard error (`warn` by default).

// On Windows a program is given a console of its own unless it says it has a window. Built
// for trying out, it keeps the console: what it says is seen wherever it was started.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

mod answers;
mod args;
mod browse;
mod kept;
mod keyboard;
mod nearby;
mod network;
#[cfg(not(target_arch = "wasm32"))]
mod paths;
mod remote;
mod root;
mod server;
mod settings;
mod sign_in;
mod together;
mod tracks;

/// What the operating system knows Blitfin by: a domain its author owns, reversed, then the
/// product (docs/decisions/0007). Its data is filed under it, and a Linux desktop finds the
/// program's entry by it, for the window. Blit's is `dev.jcquintas.blit`; it keeps nothing
/// yet. "For now", in the author's words: nothing is released, so changing it costs a rename.
const IDENTIFIER: &str = "dev.jcquintas.blitfin";

/// In a page: what a command line says comes with the page's address instead, as
/// `?server=<address>&user=<name>` and the rest of `args::USAGE` without its dashes. Never a
/// password: an address is kept and shown in too many places.
#[cfg(target_arch = "wasm32")]
fn main() {
    // What is to run before anything else (each action's entry in GPUI's list of them),
    // run once, here. A linker that finds no call to this in what the page calls takes the
    // program for one that is entered a single time, and runs all of it again at every
    // call into it: some hundreds of entries at every event and every frame (a third of
    // what the page did while it played, measured 2026-12; docs/decisions/0071).
    unsafe extern "C" {
        fn __wasm_call_ctors();
    }
    // SAFETY: the linker makes this function for every program that has such things; it
    // takes and returns nothing, and nothing ran before it that could depend on them.
    unsafe { __wasm_call_ctors() };
    app::logging::start(None);
    let asked = web_sys::window().and_then(|window| window.location().search().ok());
    let asked = asked.unwrap_or_default();
    let args: Vec<String> = url::form_urlencoded::parse(asked.trim_start_matches('?').as_bytes())
        .flat_map(|(name, value)| [format!("--{name}"), value.into_owned()])
        .collect();
    let server = args::ServerArgs::parse(&args, None).unwrap_or_else(|problem| {
        log::warn!("the page's address asks for something unknown: {problem}");
        args::ServerArgs::parse(&[], None).unwrap_or_default()
    });
    app::run("Blitfin", IDENTIFIER, move |window, cx| {
        root::Root::new(server, None, window, cx)
    });
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    app::logging::start(std::env::var("BLITFIN_LOG").ok().as_deref());
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let password = std::env::var("BLITFIN_PASSWORD").ok();
    let parsed = app::Check::take(&mut args)
        .and_then(|check| Ok((args::ServerArgs::parse(&args, password)?, check)));
    match parsed {
        Ok((server, check)) => {
            app::run("Blitfin", IDENTIFIER, move |window, cx| {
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
