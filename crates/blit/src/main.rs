//! Blit: plays a file or an address. It knows nothing about any server.
//!
//!   blit [<file, folder or address>] [--check <seconds> [--shot <png>]]
//!
//! Given a folder, or nothing, it lists what there is to play. `BLIT_LOG` sets how much it
//! says on standard error (`warn` by default).

// On Windows a program is given a console of its own unless it says it has a window. Built
// for trying out, it keeps the console: what it says is seen wherever it was started.
#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

#[cfg(not(target_arch = "wasm32"))]
mod direct;
#[cfg(not(target_arch = "wasm32"))]
mod files;
#[cfg(not(target_arch = "wasm32"))]
mod root;

#[cfg(target_arch = "wasm32")]
fn main() {}

/// What a desktop knows the program by (docs/decisions/0007): the name of its entry
/// there, and of its package.
#[cfg(not(target_arch = "wasm32"))]
const IDENTIFIER: &str = "dev.jcquintas.blit";

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    const USAGE: &str = "usage: blit [<file, folder or address>]
for a scripted run: --check <seconds> [--shot <png>] [--keys \"<keys>\"]";

    app::logging::start(std::env::var("BLIT_LOG").ok().as_deref());
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let parsed =
        app::Check::take(&mut args).and_then(|check| Ok((direct::Start::from_args(&args)?, check)));
    match parsed {
        Ok((start, check)) => {
            app::run("Blit", IDENTIFIER, move |window, cx| {
                root::Root::new(start, check, window, cx)
            });
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n{USAGE}");
            std::process::ExitCode::from(2)
        }
    }
}
