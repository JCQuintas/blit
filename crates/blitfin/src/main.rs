//! Blitfin: the Jellyfin client. It is Blit's window with a Jellyfin server as the source of
//! what is played. So far it is told what to play on the command line; see `args::USAGE`.
//!
//! `BLITFIN_LOG` sets how much it says on standard error (`warn` by default).

#[cfg(not(target_arch = "wasm32"))]
mod args;
#[cfg(not(target_arch = "wasm32"))]
mod paths;
#[cfg(not(target_arch = "wasm32"))]
mod server;

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> std::process::ExitCode {
    app::logging::start(std::env::var("BLITFIN_LOG").ok().as_deref());
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let password = std::env::var("BLITFIN_PASSWORD").ok();
    let parsed = app::Check::take(&mut args).and_then(|check| {
        let source = server::Server::new(args::ServerArgs::parse(&args, password)?)?;
        Ok((source, check))
    });
    match parsed {
        Ok((source, check)) => {
            app::run("Blitfin", move |window, cx| {
                app::PlayerView::new(Box::new(source), check, window, cx)
            });
            std::process::ExitCode::SUCCESS
        }
        Err(problem) => {
            eprintln!("{problem}\n{}", args::USAGE);
            std::process::ExitCode::from(2)
        }
    }
}
