//! The storage traits, checked the same way against every implementation.

#![cfg(not(target_arch = "wasm32"))]
// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use platform::storage::{
    BlobCache, FileBlobs, FileSecrets, FileValues, KeychainSecrets, KvStore, MemoryStore,
    SecretStore,
};
use std::{
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

/// A directory of its own for one test, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let name = format!(
            "blitfin-storage-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        Self(std::env::temp_dir().join(name))
    }

    fn files(&self) -> Vec<String> {
        let Ok(entries) = std::fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut names: Vec<String> = entries
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl AsRef<Path> for Scratch {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

/// Keys that are awkward as file names. All different, also when case is ignored.
const KEYS: [&str; 6] = ["settings", "Settings", "servers/list", "..", "con", "é %"];

async fn values_behave(store: &dyn KvStore) {
    for key in KEYS {
        assert_eq!(store.get(key).await.unwrap(), None, "{key}");
    }
    for key in KEYS {
        store.set(key, &format!("value of {key}")).await.unwrap();
    }
    for key in KEYS {
        assert_eq!(
            store.get(key).await.unwrap(),
            Some(format!("value of {key}")),
            "{key}"
        );
    }

    store.set("settings", "").await.unwrap();
    assert_eq!(
        store.get("settings").await.unwrap().as_deref(),
        Some(""),
        "an empty value is a value"
    );
    store.set("settings", "{\"volume\": 0.5}\n").await.unwrap();
    assert_eq!(
        store.get("settings").await.unwrap().as_deref(),
        Some("{\"volume\": 0.5}\n")
    );

    store.delete("settings").await.unwrap();
    assert_eq!(store.get("settings").await.unwrap(), None);
    store.delete("settings").await.unwrap();
    store.delete("never there").await.unwrap();
    assert_eq!(
        store.get("Settings").await.unwrap().as_deref(),
        Some("value of Settings"),
        "untouched"
    );
}

async fn blobs_behave(cache: &dyn BlobCache) {
    let image: Vec<u8> = (0..=255).cycle().take(70_000).collect();
    assert_eq!(cache.get("poster/1").await.unwrap(), None);
    cache.put("poster/1", image.clone()).await.unwrap();
    cache.put("poster/2", vec![]).await.unwrap();
    assert_eq!(cache.get("poster/1").await.unwrap(), Some(image));
    assert_eq!(cache.get("poster/2").await.unwrap(), Some(vec![]));
    cache.put("poster/1", vec![1, 2, 3]).await.unwrap();
    assert_eq!(cache.get("poster/1").await.unwrap(), Some(vec![1, 2, 3]));
}

async fn secrets_behave(store: &dyn SecretStore, key: &str) {
    store.delete(key).await.unwrap();
    assert_eq!(store.get(key).await.unwrap(), None);
    store.set(key, "s3cr3t é").await.unwrap();
    assert_eq!(store.get(key).await.unwrap().as_deref(), Some("s3cr3t é"));
    store.set(key, "another").await.unwrap();
    assert_eq!(store.get(key).await.unwrap().as_deref(), Some("another"));
    store.delete(key).await.unwrap();
    assert_eq!(store.get(key).await.unwrap(), None);
    store.delete(key).await.unwrap();
}

#[tokio::test]
async fn memory() {
    let store = MemoryStore::new();
    values_behave(&store).await;
    blobs_behave(&store).await;
    secrets_behave(&store, "token").await;

    // One store serves as all three kinds, and the same key means a different thing in each.
    KvStore::set(&store, "shared", "a value").await.unwrap();
    SecretStore::set(&store, "shared", "a secret")
        .await
        .unwrap();
    store.put("shared", vec![7]).await.unwrap();
    assert_eq!(
        KvStore::get(&store, "shared").await.unwrap().as_deref(),
        Some("a value")
    );
    assert_eq!(
        SecretStore::get(&store, "shared").await.unwrap().as_deref(),
        Some("a secret")
    );
    assert_eq!(
        BlobCache::get(&store, "shared").await.unwrap(),
        Some(vec![7])
    );
}

#[tokio::test]
async fn files_hold_values() {
    let scratch = Scratch::new();
    values_behave(&FileValues::new(&scratch.0)).await;
    // Nothing but the five values that were left, and nothing outside the directory.
    assert_eq!(scratch.files().len(), 5, "{:?}", scratch.files());
    assert!(
        scratch
            .files()
            .iter()
            .all(|name| name.starts_with("k-") && !name.contains('~'))
    );
}

#[tokio::test]
async fn values_survive_a_restart() {
    let scratch = Scratch::new();
    FileValues::new(&scratch.0)
        .set("servers", "[\"a\"]")
        .await
        .unwrap();
    assert_eq!(
        FileValues::new(&scratch.0)
            .get("servers")
            .await
            .unwrap()
            .as_deref(),
        Some("[\"a\"]")
    );
}

#[tokio::test]
async fn a_cache_of_files_is_pruned_from_what_was_asked_for_longest_ago() {
    use std::time::{Duration, SystemTime};
    let scratch = Scratch::new();
    let cache = FileBlobs::new(&scratch.0);
    // Nothing there yet is nothing to prune.
    assert_eq!(cache.prune(10).await.unwrap(), 0);

    // Four blobs of 100 bytes, written an hour apart, the first one longest ago.
    let age = |hours: u64| SystemTime::now() - Duration::from_secs(hours * 3600);
    for (index, name) in ["a", "b", "c", "d"].into_iter().enumerate() {
        cache.put(name, vec![0; 100]).await.unwrap();
        let file = std::fs::File::options()
            .write(true)
            .open(scratch.0.join(format!("k-{name}")))
            .unwrap();
        file.set_modified(age(4 - index as u64)).unwrap();
    }
    // Under the limit already: nothing goes.
    assert_eq!(cache.prune(400).await.unwrap(), 400);
    assert_eq!(scratch.files().len(), 4);

    // The oldest is asked for, which makes it the newest; then room for two is left.
    assert!(cache.get("a").await.unwrap().is_some());
    assert_eq!(cache.prune(250).await.unwrap(), 200);
    assert!(cache.get("a").await.unwrap().is_some());
    assert!(cache.get("d").await.unwrap().is_some());
    assert_eq!(cache.get("b").await.unwrap(), None);
    assert_eq!(cache.get("c").await.unwrap(), None);

    // Room for nothing empties it.
    assert_eq!(cache.prune(0).await.unwrap(), 0);
    assert_eq!(scratch.files().len(), 0);
}

#[tokio::test]
async fn files_hold_secrets_for_their_owner_alone() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("secrets");
    let store = FileSecrets::new(&dir);
    secrets_behave(&store, "token:server:user").await;
    store.set("token:server:user", "s3cr3t").await.unwrap();

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &std::path::Path| path.metadata().unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&dir), 0o700);
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().collect();
        assert_eq!(files.len(), 1);
        assert_eq!(mode(&files[0].as_ref().unwrap().path()), 0o600);
    }
}

#[tokio::test]
async fn files_hold_blobs() {
    let scratch = Scratch::new();
    blobs_behave(&FileBlobs::new(&scratch.0)).await;
    assert_eq!(scratch.files().len(), 2);
}

#[tokio::test]
async fn a_directory_that_cannot_be_made_is_an_error_not_a_panic() {
    let scratch = Scratch::new();
    std::fs::create_dir_all(&scratch.0).unwrap();
    let in_the_way = scratch.0.join("a-file");
    std::fs::write(&in_the_way, "x").unwrap();
    // The "directory" is a file.
    let error = FileValues::new(&in_the_way)
        .set("key", "value")
        .await
        .unwrap_err();
    assert!(error.to_string().contains("a-file"), "{error}");
    assert_eq!(
        FileValues::new(&in_the_way)
            .get("")
            .await
            .unwrap_err()
            .to_string(),
        "a storage key cannot be empty"
    );
}

/// The real keychain of whoever runs this, so only on request:
///
///   BLITFIN_TEST_KEYCHAIN=1 cargo test -p platform --test storage keychain
///
/// It writes one entry under the service "blitfin-test" and removes it again.
#[tokio::test]
async fn keychain() {
    if std::env::var_os("BLITFIN_TEST_KEYCHAIN").is_none() {
        eprintln!("skipped: BLITFIN_TEST_KEYCHAIN is not set");
        return;
    }
    secrets_behave(&KeychainSecrets::new("blitfin-test"), "storage-test").await;
}
