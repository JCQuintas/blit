// The build script of both programs (`include!` in each `build.rs`). On Windows, puts the
// program's icon into its file, as the first one there: that is the one its windows, the
// taskbar and a folder show (docs/decisions/0059, 0060). Built on another system the program
// has none, which is as well: nothing built there is given out.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../tools/package/icons/into_program.rs");
    #[cfg(windows)]
    if let Err(problem) = icon() {
        println!("cargo:warning=the icon did not go into the program: {problem}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn icon() -> Result<(), String> {
    use std::path::PathBuf;

    let var = |name: &str| std::env::var(name).map_err(|_| format!("{name} is not set"));
    if var("CARGO_CFG_TARGET_OS")? != "windows" {
        return Ok(());
    }
    let icon = PathBuf::from(var("CARGO_MANIFEST_DIR")?)
        .join("../../tools/package/icons")
        .join(format!("{}.ico", var("CARGO_PKG_NAME")?));
    // Not `canonicalize`: what that gives on Windows begins with `\\?\`.
    let icon = std::path::absolute(&icon).map_err(|problem| problem.to_string())?;
    if !icon.is_file() {
        return Err(format!("{} is not there", icon.display()));
    }
    println!("cargo:rerun-if-changed={}", icon.display());
    // What the resource compiler reads: the icon numbered 1, by its whole path, in which a
    // backslash is written twice.
    let script = PathBuf::from(var("OUT_DIR")?).join("icon.rc");
    let path = icon.display().to_string().replace('\\', "\\\\");
    std::fs::write(&script, format!("1 ICON \"{path}\"\n"))
        .map_err(|problem| problem.to_string())?;
    embed_resource::compile(&script, embed_resource::NONE)
        .manifest_required()
        .map_err(|problem| problem.to_string())
}
