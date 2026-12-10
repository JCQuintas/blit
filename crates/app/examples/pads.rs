//! Prints what the buttons of game controllers are taken for, as they are pressed: a way to
//! see whether a controller is read right, without a window (docs/decisions/0035).
//!
//! `cargo run -p app --example pads`, then press each button. A number after it is how many
//! seconds to go on for; without one it goes on until it is interrupted.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    use futures::StreamExt as _;

    // At "info" the reader says which controllers come and go, and of what kind.
    app::logging::start(Some("info"));
    if let Some(seconds) = std::env::args().nth(1).and_then(|text| text.parse().ok()) {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(seconds));
            std::process::exit(0);
        });
    }
    let mut presses = app::pad::listen();
    futures::executor::block_on(async {
        while let Some(press) = presses.next().await {
            println!(
                "{} ({:?}: {})",
                press.button.name(),
                press.kind,
                press.kind.label(press.button)
            );
        }
    });
}
