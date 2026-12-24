//! Storage on a desktop operating system: its keychain, and files in directories the app picks.
//!
//! Everything that touches the disk or the keychain runs on the `blocking` thread pool.

use super::{BlobCache, KvStore, Result, SecretStore, StorageError, Stored};
use blocking::unblock;
use std::{
    fmt::Display,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

fn failed(what: &str, error: impl Display) -> StorageError {
    StorageError(format!("{what}: {error}"))
}

/// The operating system's keychain (Keychain Services on macOS, Credential Manager on Windows,
/// the Secret Service elsewhere). Every key is an entry under one service name.
pub struct KeychainSecrets {
    service: String,
}

impl KeychainSecrets {
    /// `service` is what the entries are filed under, and what the user sees in the keychain.
    pub fn new(service: impl Into<String>) -> Self {
        Self {
            service: service.into(),
        }
    }

    fn entry(service: &str, key: &str) -> Result<keyring::Entry> {
        keyring::Entry::new(service, key).map_err(|error| failed("keychain", error))
    }
}

impl SecretStore for KeychainSecrets {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        let (service, key) = (self.service.clone(), key.to_owned());
        Box::pin(unblock(move || {
            match Self::entry(&service, &key)?.get_password() {
                Ok(secret) => Ok(Some(secret)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(failed("keychain", error)),
            }
        }))
    }

    fn set<'a>(&'a self, key: &'a str, secret: &'a str) -> Stored<'a, ()> {
        let (service, key, secret) = (self.service.clone(), key.to_owned(), secret.to_owned());
        Box::pin(unblock(move || {
            Self::entry(&service, &key)?
                .set_password(&secret)
                .map_err(|error| failed("keychain", error))
        }))
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        let (service, key) = (self.service.clone(), key.to_owned());
        Box::pin(unblock(move || {
            match Self::entry(&service, &key)?.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(failed("keychain", error)),
            }
        }))
    }
}

/// The file a key is kept in. Keys are free text; file names are not, so: lowercase letters,
/// digits, `-`, `_` and `.` stay, every other byte becomes `%XX`, and the name gets a prefix.
/// Upper case is escaped because some file systems do not tell the cases apart, a final dot
/// because Windows drops it, and the prefix keeps clear of names Windows reserves (`con`, `nul`).
fn file_name(key: &str) -> Result<String> {
    if key.is_empty() {
        return Err(StorageError("a storage key cannot be empty".to_owned()));
    }
    let mut name = String::from("k-");
    for (index, byte) in key.bytes().enumerate() {
        let last = index + 1 == key.len();
        let plain = byte.is_ascii_lowercase()
            || byte.is_ascii_digit()
            || matches!(byte, b'-' | b'_')
            || (byte == b'.' && !last);
        if plain {
            name.push(char::from(byte));
        } else {
            name.push_str(&format!("%{byte:02X}"));
        }
    }
    // File names are limited to 255 bytes nearly everywhere; this leaves room for the suffix
    // of a temporary file.
    if name.len() > 200 {
        return Err(StorageError(format!(
            "storage key too long ({} bytes)",
            key.len()
        )));
    }
    Ok(name)
}

fn read(path: &Path) -> Result<Option<Vec<u8>>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(failed(&path.display().to_string(), error)),
    }
}

/// Replaces a file as a whole: the new content goes to a temporary neighbour, which is then
/// renamed over the old file. A crash at any point leaves the old content or the new. With
/// `durable`, the content is also on the disk before the rename, so the same holds for a power
/// cut. With `private`, the directory and the file are for their owner alone, where the system
/// knows such a thing (Unix; on Windows a user's own directories already are).
fn write(dir: &Path, name: &str, bytes: &[u8], durable: bool, private: bool) -> Result<()> {
    static WRITES: AtomicU64 = AtomicU64::new(0);
    // `~` is never produced by `file_name`, so a temporary file cannot be taken for a value.
    let unique = format!(
        "{}-{}",
        std::process::id(),
        WRITES.fetch_add(1, Ordering::Relaxed)
    );
    let (target, temporary) = (dir.join(name), dir.join(format!("{name}~{unique}")));
    let written = (|| {
        fs::create_dir_all(dir)?;
        let mut options = fs::OpenOptions::new();
        options.write(true).create(true).truncate(true);
        #[cfg(unix)]
        if private {
            use std::os::unix::fs::{OpenOptionsExt as _, PermissionsExt as _};
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
            options.mode(0o600);
        }
        #[cfg(not(unix))]
        let _ = private;
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        if durable {
            file.sync_all()?;
        }
        drop(file);
        fs::rename(&temporary, &target)
    })();
    written.map_err(|error| {
        // Best effort: the failure being reported matters more than this one.
        let _ = fs::remove_file(&temporary);
        failed(&target.display().to_string(), error)
    })
}

fn delete(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(&path.display().to_string(), error)),
    }
}

/// Where a program keeps its settings by each platform's own convention: `identifier`
/// under Application Support on macOS, `name` under the roaming profile on Windows, and
/// `name` in small letters under `XDG_CONFIG_HOME` elsewhere. `env` is the environment,
/// and `None` the answer where that names no home.
pub fn settings_dir(
    identifier: &str,
    name: &str,
    env: impl Fn(&str) -> Option<PathBuf>,
) -> Option<PathBuf> {
    if cfg!(target_os = "macos") {
        env("HOME").map(|home| home.join("Library/Application Support").join(identifier))
    } else if cfg!(windows) {
        env("APPDATA").map(|roaming| roaming.join(name))
    } else {
        // A relative XDG_CONFIG_HOME is to be ignored, says the XDG base directory
        // specification.
        env("XDG_CONFIG_HOME")
            .filter(|dir| dir.is_absolute())
            .or_else(|| env("HOME").map(|home| home.join(".config")))
            .map(|config| config.join(name.to_lowercase()))
    }
}

/// One file per key in a directory, which is created when first written to.
pub struct FileValues {
    dir: PathBuf,
}

impl FileValues {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// [`KvStore::set`] done on the calling thread, for where a future that stays on its
    /// thread is of no use. Blocks.
    pub fn set_now(&self, key: &str, value: &str) -> Result<()> {
        write(&self.dir, &file_name(key)?, value.as_bytes(), true, false)
    }
}

impl KvStore for FileValues {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        let (dir, name) = (self.dir.clone(), file_name(key));
        Box::pin(unblock(move || {
            let path = dir.join(name?);
            let Some(bytes) = read(&path)? else {
                return Ok(None);
            };
            String::from_utf8(bytes)
                .map(Some)
                .map_err(|error| failed(&path.display().to_string(), error))
        }))
    }

    fn set<'a>(&'a self, key: &'a str, value: &'a str) -> Stored<'a, ()> {
        let (dir, name, value) = (self.dir.clone(), file_name(key), value.to_owned());
        Box::pin(unblock(move || {
            write(&dir, &name?, value.as_bytes(), true, false)
        }))
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        let (dir, name) = (self.dir.clone(), file_name(key));
        Box::pin(unblock(move || delete(&dir.join(name?))))
    }
}

/// Secrets in plain files, one per key, for where there is no keychain to ask: a machine
/// without a desktop session, a scripted run. Nothing is encrypted. The directory and the files
/// are made for their owner alone, and whoever can read them anyway can read the secrets, so a
/// program uses this only when it was asked to.
pub struct FileSecrets(FileValues);

impl FileSecrets {
    /// `dir` should hold nothing else: it is closed to everyone but its owner.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self(FileValues::new(dir))
    }
}

impl SecretStore for FileSecrets {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        KvStore::get(&self.0, key)
    }

    fn set<'a>(&'a self, key: &'a str, secret: &'a str) -> Stored<'a, ()> {
        let (dir, name, secret) = (self.0.dir.clone(), file_name(key), secret.to_owned());
        Box::pin(unblock(move || {
            write(&dir, &name?, secret.as_bytes(), true, true)
        }))
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        KvStore::delete(&self.0, key)
    }
}

/// One file per key in a cache directory, which is created when first written to. It grows
/// until [`FileBlobs::prune`] is called; a file's modification time is when it was last asked
/// for, which is what pruning goes by.
pub struct FileBlobs {
    dir: PathBuf,
}

impl FileBlobs {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Brings the cache down to at most `keep` bytes by removing what was asked for longest
    /// ago. Returns how many bytes are left. A cache that does not exist yet has nothing in it.
    pub fn prune(&self, keep: u64) -> Stored<'_, u64> {
        let dir = self.dir.clone();
        Box::pin(unblock(move || prune(&dir, keep)))
    }
}

fn prune(dir: &Path, keep: u64) -> Result<u64> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(failed(&dir.display().to_string(), error)),
    };
    // What cannot be looked at is left alone: another program may be writing it.
    let mut files: Vec<_> = entries
        .filter_map(|entry| {
            let entry = entry.ok()?;
            let about = entry.metadata().ok().filter(fs::Metadata::is_file)?;
            Some((about.modified().ok()?, about.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    // The longest unasked-for first.
    files.sort();
    for (_, size, path) in files {
        if total <= keep {
            break;
        }
        // Gone already is as good as removed.
        if delete(&path).is_ok() {
            total -= size;
        }
    }
    Ok(total)
}

impl BlobCache for FileBlobs {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<Vec<u8>>> {
        let (dir, name) = (self.dir.clone(), file_name(key));
        Box::pin(unblock(move || {
            let path = dir.join(name?);
            let found = read(&path)?;
            if found.is_some() {
                // Asked for just now: the last to go when the cache is pruned. Best effort; a
                // cache that cannot note this still serves.
                let now = std::time::SystemTime::now();
                let _ = fs::File::options()
                    .write(true)
                    .open(&path)
                    .and_then(|file| file.set_modified(now));
            }
            Ok(found)
        }))
    }

    fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>) -> Stored<'a, ()> {
        let (dir, name) = (self.dir.clone(), file_name(key));
        Box::pin(unblock(move || write(&dir, &name?, &bytes, false, false)))
    }
}

#[cfg(test)]
mod tests {
    use super::file_name;

    #[test]
    fn keys_become_file_names_that_are_safe_everywhere() {
        assert_eq!(file_name("settings").unwrap(), "k-settings");
        assert_eq!(
            file_name("servers/list.json").unwrap(),
            "k-servers%2Flist.json"
        );
        // Never a path out of the directory, never a hidden or a reserved name.
        assert_eq!(file_name("..").unwrap(), "k-.%2E");
        assert_eq!(
            file_name("../../etc/passwd").unwrap(),
            "k-..%2F..%2Fetc%2Fpasswd"
        );
        assert_eq!(file_name("con").unwrap(), "k-con");
        assert_eq!(file_name("trailing.").unwrap(), "k-trailing%2E");
        // Distinct on a file system that ignores case.
        assert_eq!(file_name("Abc").unwrap(), "k-%41bc");
        assert_ne!(
            file_name("Abc").unwrap().to_lowercase(),
            file_name("abc").unwrap().to_lowercase()
        );
        assert_eq!(file_name("é %").unwrap(), "k-%C3%A9%20%25");
    }

    #[test]
    fn keys_that_cannot_be_file_names_are_refused() {
        assert!(file_name("").is_err());
        assert!(file_name(&"a".repeat(198)).is_ok());
        assert!(file_name(&"a".repeat(199)).is_err());
        assert!(file_name(&"é".repeat(40)).is_err());
    }
}
