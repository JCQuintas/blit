//! Where Blitfin keeps its things.

use std::path::PathBuf;

/// What the operating system files Blitfin's data under: a domain its author owns, reversed,
/// then the product (docs/decisions/0007). Blit's is `dev.jcquintas.blit`; it keeps nothing
/// yet. "For now", in the author's words: nothing is released, so changing it costs a rename.
pub const IDENTIFIER: &str = "dev.jcquintas.blitfin";

/// The directory for settings and other small things that must survive.
///
/// `BLITFIN_CONFIG_DIR` overrides the usual place, for tests and for keeping everything on a
/// removable drive.
pub fn config_dir() -> Result<PathBuf, String> {
    config_dir_from(|name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    })
}

/// Each platform's own convention: the identifier under Application Support on macOS, the
/// program's name under the roaming profile on Windows, and under `XDG_CONFIG_HOME` elsewhere.
fn config_dir_from(env: impl Fn(&str) -> Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(dir) = env("BLITFIN_CONFIG_DIR") {
        return Ok(dir);
    }
    let dir = if cfg!(target_os = "macos") {
        env("HOME").map(|home| home.join("Library/Application Support").join(IDENTIFIER))
    } else if cfg!(windows) {
        env("APPDATA").map(|roaming| roaming.join("Blitfin"))
    } else {
        // A relative XDG_CONFIG_HOME is to be ignored, says the XDG base directory specification.
        env("XDG_CONFIG_HOME")
            .filter(|dir| dir.is_absolute())
            .or_else(|| env("HOME").map(|home| home.join(".config")))
            .map(|config| config.join("blitfin"))
    };
    dir.ok_or_else(|| {
        "cannot tell where settings go: the environment names no home directory".to_owned()
    })
}

/// The directory for what can be fetched again, such as pictures. `BLITFIN_CACHE_DIR`
/// overrides the usual place.
pub fn cache_dir() -> Result<PathBuf, String> {
    cache_dir_from(|name| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    })
}

/// Each platform's own convention again: the identifier under Caches on macOS, under the local
/// profile on Windows, and under `XDG_CACHE_HOME` elsewhere.
fn cache_dir_from(env: impl Fn(&str) -> Option<PathBuf>) -> Result<PathBuf, String> {
    if let Some(dir) = env("BLITFIN_CACHE_DIR") {
        return Ok(dir);
    }
    let dir = if cfg!(target_os = "macos") {
        env("HOME").map(|home| home.join("Library/Caches").join(IDENTIFIER))
    } else if cfg!(windows) {
        env("LOCALAPPDATA").map(|local| local.join("Blitfin").join("cache"))
    } else {
        env("XDG_CACHE_HOME")
            .filter(|dir| dir.is_absolute())
            .or_else(|| env("HOME").map(|home| home.join(".cache")))
            .map(|cache| cache.join("blitfin"))
    };
    dir.ok_or_else(|| {
        "cannot tell where the cache goes: the environment names no home directory".to_owned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(env: &[(&str, &str)]) -> Result<PathBuf, String> {
        config_dir_from(|name| {
            env.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| PathBuf::from(value))
        })
    }

    #[test]
    fn the_cache_has_its_own_place_and_its_own_override() {
        let cache = |env: &[(&str, &str)]| {
            cache_dir_from(|name| {
                env.iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, value)| PathBuf::from(value))
            })
        };
        let home = [("HOME", "/home/someone")];
        assert_ne!(cache(&home), dir(&home));
        assert!(cache(&home).is_ok_and(|dir| dir.starts_with("/home/someone")));
        let moved = [
            ("BLITFIN_CACHE_DIR", "/elsewhere"),
            ("HOME", "/home/someone"),
        ];
        assert_eq!(cache(&moved), Ok(PathBuf::from("/elsewhere")));
        assert!(cache(&[]).is_err());
    }

    #[test]
    fn the_override_wins() {
        let env = [
            ("BLITFIN_CONFIG_DIR", "/somewhere/else"),
            ("HOME", "/home/someone"),
        ];
        assert_eq!(dir(&env), Ok(PathBuf::from("/somewhere/else")));
    }

    #[test]
    fn without_a_home_there_is_nowhere() {
        assert!(dir(&[]).is_err());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_files_it_under_the_identifier() {
        assert_eq!(
            dir(&[("HOME", "/Users/someone")]),
            Ok(PathBuf::from(
                "/Users/someone/Library/Application Support/dev.jcquintas.blitfin"
            ))
        );
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn elsewhere_on_unix_it_follows_xdg() {
        assert_eq!(
            dir(&[("HOME", "/home/someone")]),
            Ok(PathBuf::from("/home/someone/.config/blitfin"))
        );
        let env = [
            ("HOME", "/home/someone"),
            ("XDG_CONFIG_HOME", "/data/config"),
        ];
        assert_eq!(dir(&env), Ok(PathBuf::from("/data/config/blitfin")));
        // A relative one does not count.
        let env = [("HOME", "/home/someone"), ("XDG_CONFIG_HOME", "config")];
        assert_eq!(
            dir(&env),
            Ok(PathBuf::from("/home/someone/.config/blitfin"))
        );
    }
}
