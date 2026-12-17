//! What the packaging says has to agree with the workspace.

/// The Flatpaks build with a Rust they fetch by name (docs/decisions/0056). It has to be the
/// one `rust-toolchain.toml` names: an older one may not build the pinned GPUI.
#[test]
fn the_flatpaks_build_with_the_pinned_rust() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
    let read = |path: &str| std::fs::read_to_string(format!("{root}/{path}")).expect(path);
    let pinned = read("rust-toolchain.toml");
    let channel = pinned
        .lines()
        .find_map(|line| line.strip_prefix("channel = \"")?.strip_suffix('"'))
        .expect("rust-toolchain.toml names a channel");
    let fetched = read("tools/package/flatpak/rust.yml");
    let archives = fetched
        .lines()
        .filter(|line| line.trim_start().starts_with("url:"))
        .count();
    assert!(archives > 0, "rust.yml fetches nothing");
    assert_eq!(
        fetched.matches(&format!("/rust-{channel}-")).count(),
        archives,
        "tools/package/flatpak/rust.yml fetches another Rust than {channel}"
    );
}
