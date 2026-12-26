//! What the server answered, kept to show at once the next time the same is asked, while it
//! is asked again (docs/decisions/0072). In memory for this run, and on disk between runs
//! where there is one: a page has its memory only.
//!
//! Nothing here says an answer still holds. Whoever shows a kept one asks again behind it.

use serde::{Serialize, de::DeserializeOwned};
use std::{
    collections::HashMap,
    marker::PhantomData,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use web_time::Instant;

/// How much of them may stay on disk for one user, in bytes, when the program starts. An
/// answer is some tens of kilobytes.
#[cfg(not(target_arch = "wasm32"))]
const ON_DISK: u64 = 32 * 1024 * 1024;

/// Something asked of the server whose answer, a `T`, is worth keeping. Two that ask the
/// same are told by `what` they ask, a line of text.
pub(crate) struct Asked<T> {
    what: String,
    answer: PhantomData<fn() -> T>,
}

impl<T> Asked<T> {
    pub(crate) fn new(what: String) -> Self {
        Self {
            what,
            answer: PhantomData,
        }
    }
}

/// An answer as text, and when it came in this run: `None` for one an earlier run kept.
type Known = HashMap<String, (Option<Instant>, Arc<str>)>;

/// One user's on one server.
pub(crate) struct Answers {
    // ponytail: grows with what is looked at in a run, a text to a screen. Let the oldest go
    // once somebody keeps the program open for weeks.
    known: Mutex<Known>,
    #[cfg(not(target_arch = "wasm32"))]
    disk: Option<platform::storage::FileBlobs>,
}

impl Answers {
    /// Of the user `user` on the server `server`, by the ids the server gave: on disk each
    /// user's are a folder of their own, to be forgotten alone.
    pub(crate) fn new(server: &str, user: &str) -> Self {
        // A page has no folders.
        #[cfg(target_arch = "wasm32")]
        let _ = (server, user);
        Self {
            known: Mutex::default(),
            #[cfg(not(target_arch = "wasm32"))]
            disk: folder(server, user).map(platform::storage::FileBlobs::new),
        }
    }

    fn known(&self) -> MutexGuard<'_, Known> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// What was answered the last time, if that is kept. An answer that another version of
    /// the program kept, and this one cannot read, is as good as none.
    pub(crate) async fn kept<T: DeserializeOwned>(&self, asked: &Asked<T>) -> Option<T> {
        let known = self.known().get(&asked.what).map(|(_, text)| text.clone());
        let text = match known {
            Some(text) => text,
            None => {
                let text: Arc<str> = self.read(&asked.what).await?.into();
                let mut known = self.known();
                // What came meanwhile is newer.
                let kept = known.entry(asked.what.clone()).or_insert((None, text));
                kept.1.clone()
            }
        };
        serde_json::from_str(&text).ok()
    }

    /// Whether the answer came no longer ago than `ago`, in this run.
    pub(crate) fn newer_than<T>(&self, asked: &Asked<T>, ago: Duration) -> bool {
        let came = self.known().get(&asked.what).and_then(|(came, _)| *came);
        came.is_some_and(|came| came.elapsed() < ago)
    }

    /// Keeps `answer` as what the server says to `asked`.
    pub(crate) async fn keep<T: Serialize>(&self, asked: &Asked<T>, answer: &T) {
        let text = match serde_json::to_string(answer) {
            Ok(text) => text,
            Err(problem) => return log::warn!("an answer could not be kept: {problem}"),
        };
        let came = Some(Instant::now());
        self.known()
            .insert(asked.what.clone(), (came, text.as_str().into()));
        self.write(&asked.what, text).await;
    }

    /// Lets go of all of them, on disk too: for when the user signs out.
    pub(crate) async fn forget(&self) {
        self.known().clear();
        self.prune(0).await;
    }

    /// Cuts what earlier runs kept on disk back to size.
    pub(crate) async fn tidy(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        self.prune(ON_DISK).await;
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl Answers {
    async fn read(&self, what: &str) -> Option<String> {
        use platform::storage::BlobCache;
        let name = file(what);
        let file = self.disk.as_ref()?.get(&name).await;
        let file = file.unwrap_or_else(|problem| {
            log::warn!("a kept answer could not be read: {problem}");
            None
        })?;
        let text = String::from_utf8(file).ok()?;
        // The file says what it answers: two questions may come to the same name.
        let (answers, text) = text.split_once('\n')?;
        (answers == what).then(|| text.to_owned())
    }

    async fn write(&self, what: &str, text: String) {
        use platform::storage::BlobCache;
        let Some(disk) = &self.disk else {
            return;
        };
        let name = file(what);
        let kept = disk.put(&name, format!("{what}\n{text}").into_bytes());
        if let Err(problem) = kept.await {
            log::warn!("an answer could not be kept between runs: {problem}");
        }
    }

    async fn prune(&self, keep: u64) {
        let Some(disk) = &self.disk else {
            return;
        };
        match disk.prune(keep).await {
            Ok(left) => log::info!("the answers kept hold {left} bytes"),
            Err(problem) => log::warn!("the answers kept could not be pruned: {problem}"),
        }
    }
}

/// A page keeps them for as long as it is open.
#[cfg(target_arch = "wasm32")]
impl Answers {
    async fn read(&self, _: &str) -> Option<String> {
        None
    }

    async fn write(&self, _: &str, _: String) {}

    async fn prune(&self, _: u64) {}
}

/// Where one user's are kept. `None` where there is nowhere, and they stay in memory.
#[cfg(not(target_arch = "wasm32"))]
fn folder(server: &str, user: &str) -> Option<std::path::PathBuf> {
    // A server says its id and its users' itself: only what is harmless in a name is taken.
    let plain = |id: &str| -> String { id.chars().filter(char::is_ascii_alphanumeric).collect() };
    let (server, user) = (plain(server), plain(user));
    if server.is_empty() || user.is_empty() {
        return None;
    }
    match crate::paths::cache_dir() {
        Ok(cache) => Some(cache.join("answers").join(format!("{server}-{user}"))),
        Err(problem) => {
            log::warn!("answers are not kept between runs: {problem}");
            None
        }
    }
}

/// The file an answer to `what` goes in. What is asked can be long, and a name cannot.
#[cfg(not(target_arch = "wasm32"))]
fn file(what: &str) -> String {
    use std::hash::{Hash, Hasher};
    // The same for the same text while the program is the same build, which is all a cache
    // needs: another build asks the server once more.
    let mut hasher = std::hash::DefaultHasher::new();
    what.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    fn answers(dir: &std::path::Path) -> Answers {
        Answers {
            known: Mutex::default(),
            disk: Some(platform::storage::FileBlobs::new(dir)),
        }
    }

    fn scratch() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("blitfin-answers-{}", uuid::Uuid::new_v4()))
    }

    #[tokio::test]
    async fn an_answer_kept_is_there_for_the_next_run_and_gone_once_forgotten() {
        let dir = scratch();
        let asked = || Asked::<Vec<String>>::new("items of a library".to_owned());
        let first = answers(&dir);
        assert_eq!(first.kept(&asked()).await, None);
        first.keep(&asked(), &vec!["a film".to_owned()]).await;
        assert_eq!(first.kept(&asked()).await, Some(vec!["a film".to_owned()]));
        assert!(first.newer_than(&asked(), Duration::from_secs(60)));

        // Another run: from the disk, and not as something that came just now.
        let second = answers(&dir);
        assert!(!second.newer_than(&asked(), Duration::from_secs(60)));
        assert_eq!(second.kept(&asked()).await, Some(vec!["a film".to_owned()]));
        assert!(!second.newer_than(&asked(), Duration::from_secs(60)));
        // Something else asked is not answered by it.
        let other = Asked::<Vec<String>>::new("items of another".to_owned());
        assert_eq!(second.kept(&other).await, None);
        // Nor is the same asked for an answer of another shape.
        let shaped = Asked::<u32>::new("items of a library".to_owned());
        assert_eq!(second.kept(&shaped).await, None);

        second.forget().await;
        assert_eq!(second.kept(&asked()).await, None);
        assert_eq!(answers(&dir).kept(&asked()).await, None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn a_file_that_answers_something_else_is_not_taken() {
        use platform::storage::BlobCache;
        let dir = scratch();
        let kept = answers(&dir);
        let asked = Asked::<u32>::new("how many".to_owned());
        let disk = platform::storage::FileBlobs::new(&dir);
        let other = b"how much\n7".to_vec();
        let name = file("how many");
        disk.put(&name, other).await.unwrap();
        assert_eq!(kept.kept(&asked).await, None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_users_folder_is_named_by_nothing_a_server_could_lead_astray_with() {
        // Whatever the cache directory is here, the last part is all the ids give.
        if let Some(folder) = folder("../../se-rv/er", "u\\s:er") {
            assert_eq!(folder.file_name().unwrap(), "server-user");
        }
        assert_eq!(folder("..", "user"), None);
    }
}
