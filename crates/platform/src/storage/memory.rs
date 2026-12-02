use super::{BlobCache, KvStore, SecretStore, Stored};
use std::{cell::RefCell, collections::HashMap};

type Texts = RefCell<HashMap<String, String>>;

/// All three kinds of storage, kept in memory and gone with the process. For tests, and for a
/// platform that has no real storage wired up yet. The three kinds do not share keys.
#[derive(Default)]
pub struct MemoryStore {
    secrets: Texts,
    values: Texts,
    blobs: RefCell<HashMap<String, Vec<u8>>>,
}

impl MemoryStore {
    pub fn new() -> Self {
        Self::default()
    }
}

fn get<'a>(texts: &'a Texts, key: &'a str) -> Stored<'a, Option<String>> {
    Box::pin(async move { Ok(texts.borrow().get(key).cloned()) })
}

fn set<'a>(texts: &'a Texts, key: &'a str, value: &'a str) -> Stored<'a, ()> {
    Box::pin(async move {
        texts.borrow_mut().insert(key.to_owned(), value.to_owned());
        Ok(())
    })
}

fn delete<'a>(texts: &'a Texts, key: &'a str) -> Stored<'a, ()> {
    Box::pin(async move {
        texts.borrow_mut().remove(key);
        Ok(())
    })
}

impl SecretStore for MemoryStore {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        get(&self.secrets, key)
    }

    fn set<'a>(&'a self, key: &'a str, secret: &'a str) -> Stored<'a, ()> {
        set(&self.secrets, key, secret)
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        delete(&self.secrets, key)
    }
}

impl KvStore for MemoryStore {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<String>> {
        get(&self.values, key)
    }

    fn set<'a>(&'a self, key: &'a str, value: &'a str) -> Stored<'a, ()> {
        set(&self.values, key, value)
    }

    fn delete<'a>(&'a self, key: &'a str) -> Stored<'a, ()> {
        delete(&self.values, key)
    }
}

impl BlobCache for MemoryStore {
    fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<Vec<u8>>> {
        Box::pin(async move { Ok(self.blobs.borrow().get(key).cloned()) })
    }

    fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>) -> Stored<'a, ()> {
        Box::pin(async move {
            self.blobs.borrow_mut().insert(key.to_owned(), bytes);
            Ok(())
        })
    }
}
