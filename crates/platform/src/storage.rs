//! Storage behind traits (plan D10): secrets, small named values, and a cache for bigger data.
//!
//! Every call returns a future and none of them blocks: the native implementations do their
//! file and keychain work on a thread pool, and a browser's storage is asynchronous anyway. The
//! futures are not `Send`, so they are awaited where they are made, which in the app is the UI
//! thread.

mod memory;
#[cfg(not(target_arch = "wasm32"))]
mod native;
#[cfg(target_arch = "wasm32")]
mod web;

pub use memory::MemoryStore;
#[cfg(not(target_arch = "wasm32"))]
pub use native::{FileBlobs, FileSecrets, FileValues, KeychainSecrets, settings_dir};
use std::{fmt, future::Future, pin::Pin};
#[cfg(target_arch = "wasm32")]
pub use web::PageValues;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StorageError(pub String);

impl fmt::Display for StorageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for StorageError {}

pub type Result<T> = std::result::Result<T, StorageError>;

/// The answer of a storage call, once awaited.
pub type Stored<'a, T> = Pin<Box<dyn Future<Output = Result<T>> + 'a>>;

/// Access tokens and the like, kept by the operating system where it has a place for them.
pub trait SecretStore {
    /// `None` when nothing is stored under `key`.
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>>;
    fn set<'a>(&'a self, key: &'a str, secret: &'a str) -> Stored<'a, ()>;
    /// Deleting what is not there is not an error.
    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()>;
}

/// Small named texts that must survive: settings, the list of servers, remembered choices.
pub trait KvStore {
    /// `None` when nothing is stored under `key`.
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>>;
    /// Replaces the value as a whole: a reader sees the old text or the new, never a mix.
    fn set<'a>(&'a self, key: &'a str, value: &'a str) -> Stored<'a, ()>;
    /// Deleting what is not there is not an error.
    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()>;
}

/// A store that several hold is one all the same.
impl<S: KvStore + ?Sized> KvStore for std::rc::Rc<S> {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        (**self).get(key)
    }
    fn set<'a>(&'a self, key: &'a str, value: &'a str) -> Stored<'a, ()> {
        (**self).set(key, value)
    }
    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        (**self).delete(key)
    }
}

/// Bigger data that can be fetched again, such as images. A cache may forget anything at any
/// time, so `None` is always a possible answer.
pub trait BlobCache {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<Vec<u8>>>;
    fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>) -> Stored<'a, ()>;
}
