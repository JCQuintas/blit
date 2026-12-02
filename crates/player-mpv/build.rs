// Tells the linker where libmpv lives when that is not a default search path (Homebrew on macOS).
//
// `--variable=libdir` rather than `--libs`: Homebrew's mpv.pc requires keg-only packages that
// are not on the pkg-config path, so `--libs` fails there. Without pkg-config nothing is added
// and the linker's own search paths have to do.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let Ok(output) = std::process::Command::new("pkg-config")
        .args(["--variable=libdir", "mpv"])
        .output()
    else {
        return;
    };
    let dir = String::from_utf8_lossy(&output.stdout);
    if !dir.trim().is_empty() {
        println!("cargo:rustc-link-search=native={}", dir.trim());
    }
}
