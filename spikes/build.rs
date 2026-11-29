// Tells the linker where libmpv lives (Homebrew on macOS is not on the default search path).
// The `video` bin links it via `#[link(name = "mpv")]`; `grid` does not use it.
//
// `--variable=libdir` instead of `--libs`: Homebrew's mpv.pc requires keg-only packages
// (libarchive) that are not on the pkg-config path, so `--libs` fails there.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let Ok(out) = std::process::Command::new("pkg-config")
        .args(["--variable=libdir", "mpv"])
        .output()
    else {
        return;
    };
    let dir = String::from_utf8_lossy(&out.stdout);
    if !dir.trim().is_empty() {
        println!("cargo:rustc-link-search=native={}", dir.trim());
    }
}
