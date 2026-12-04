//! Blit: plays a file or an address. It knows nothing about any server.
//!
//!   blit <file or address> [--check <seconds> [--shot <png>]]
//!
//! `BLIT_LOG` sets how much it says on standard error (`warn` by default).

#[cfg(not(target_arch = "wasm32"))]
mod direct;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    const USAGE: &str = "usage: blit <file or address>
for a scripted run: --check <seconds> [--shot <png>] [--keys \"<keys>\"]";

    app::logging::start(std::env::var("BLIT_LOG").ok().as_deref());
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let parsed = app::Check::take(&mut args)
        .and_then(|check| Ok((direct::Direct::from_args(&args)?, check)));
    match parsed {
        Ok((source, check)) => {
            app::run("Blit", move |window, cx| {
                app::PlayerView::new(Box::new(source), check, window, cx)
            });
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n{USAGE}");
            std::process::ExitCode::from(2)
        }
    }
}
