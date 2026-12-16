//! Storage in a browser: the page's own (`localStorage`), which keeps texts under names for
//! the page's origin until somebody clears it.
//!
//! It is all a page has that survives and is there at once, so secrets go there too. Any
//! script that runs in a page of the same origin can read it (docs/web.md says what follows
//! from that).

use super::{KvStore, Result, SecretStore, StorageError, Stored};
use wasm_bindgen::JsValue;

/// Texts kept by the page, each under a name that starts with `prefix`, so that two kinds of
/// them, or two programs at one origin, do not meet.
pub struct PageValues {
    prefix: String,
}

fn failed(what: &str, error: &JsValue) -> StorageError {
    // What a browser says when it is full, or when the user has storage switched off.
    let why = js_sys::Error::from(error.clone()).message();
    StorageError(format!("the page's storage: {what}: {why}"))
}

impl PageValues {
    pub fn new(prefix: impl Into<String>) -> Self {
        Self {
            prefix: prefix.into(),
        }
    }

    fn storage() -> Result<web_sys::Storage> {
        let window = web_sys::window().ok_or(StorageError("there is no page".to_owned()))?;
        window
            .local_storage()
            .map_err(|error| failed("opening it", &error))?
            .ok_or(StorageError("the page has no storage".to_owned()))
    }

    fn name(&self, key: &str) -> String {
        format!("{}{key}", self.prefix)
    }

    fn get_now(&self, key: &str) -> Result<Option<String>> {
        Self::storage()?
            .get_item(&self.name(key))
            .map_err(|error| failed("reading", &error))
    }

    /// Keeps `value` at once. The page's storage never makes anybody wait.
    pub fn set_now(&self, key: &str, value: &str) -> Result<()> {
        Self::storage()?
            .set_item(&self.name(key), value)
            .map_err(|error| failed("writing", &error))
    }

    fn delete_now(&self, key: &str) -> Result<()> {
        Self::storage()?
            .remove_item(&self.name(key))
            .map_err(|error| failed("removing", &error))
    }
}

impl KvStore for PageValues {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        Box::pin(async move { self.get_now(key) })
    }

    fn set<'a>(&'a self, key: &'a str, value: &'a str) -> Stored<'a, ()> {
        Box::pin(async move { self.set_now(key, value) })
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        Box::pin(async move { self.delete_now(key) })
    }
}

impl SecretStore for PageValues {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        Box::pin(async move { self.get_now(key) })
    }

    fn set<'a>(&'a self, key: &'a str, secret: &'a str) -> Stored<'a, ()> {
        Box::pin(async move { self.set_now(key, secret) })
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        Box::pin(async move { self.delete_now(key) })
    }
}
