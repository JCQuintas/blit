# 0012: Storage traits and their native implementations

Status: accepted (2026-12-02). Implements D10 for desktop. The browser implementations the plan
asks for in §5.6 are not written yet.

## Decision

- **Three traits in `platform::storage`**, as the plan names them: `SecretStore` (tokens),
  `KvStore` (small named texts that must survive: settings, servers, remembered choices) and
  `BlobCache` (bigger data that can be fetched again).
- **Every call returns a boxed future that is not `Send`.** That one shape fits the browser,
  whose storage is asynchronous and tied to one thread, and the desktop, where the
  implementations do their work on the `blocking` thread pool, so awaiting them never blocks the
  UI thread (plan §12). The traits stay usable as `dyn`, which keeps the code that uses them free
  of type parameters and lets tests pass in `MemoryStore`.
- **The app chooses the directories.** `FileValues` and `FileBlobs` take a path. Where settings
  and caches live depends on the bundle identifier, which is not decided yet (ADR 0007).
- **Keys are free text, file names are not.** A key becomes `k-` plus the key with everything
  but lowercase letters, digits, `-`, `_` and inner dots written as `%XX`. That keeps a key from
  naming a path, from colliding with another on a file system that ignores case, and from
  hitting a name Windows reserves.
- **A value is replaced as a whole.** It is written to a temporary neighbour, synced, and renamed
  over the old file, so a crash or a power cut leaves the old text or the new.
- **Secrets go to the OS keychain** through the `keyring` crate: Keychain Services on macOS,
  Credential Manager on Windows, the Secret Service on Linux.

## Verified and not verified

- The same checks run against `MemoryStore`, `FileValues` and `FileBlobs`
  (`crates/platform/tests/storage.rs`).
- `KeychainSecrets` passed the same checks against the real macOS keychain. That test only runs
  on request (`BLITFIN_TEST_KEYCHAIN=1`), because it writes to the keychain of whoever runs it.
- Not run: the keychain on Windows and Linux. On Linux the Secret Service needs a running
  keyring daemon, which a minimal desktop may not have; what to do then (a file readable only by
  the user, most likely) is still to be decided, with a real Linux session to test on.

## Not done

- Browser implementations (IndexedDB, Cache API).
- (Done since: `FileBlobs::prune`, see ADR 0020.) `FileBlobs` never deletes anything. Pruning
  by age and total size comes with the image cache, the first thing that fills it.
