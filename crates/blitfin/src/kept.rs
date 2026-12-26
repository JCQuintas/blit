//! Where things are kept between runs: files in the settings directory, the system's keychain
//! for access tokens, a directory of pictures. A page has its browser's storage for the first
//! two, and its browser's own cache for the third.

use gpui::App;
use platform::storage::{BlobCache, SecretStore};

/// Small named texts that survive: settings, the servers signed in to.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use platform::storage::FileValues as Values;
#[cfg(target_arch = "wasm32")]
pub(crate) use platform::storage::PageValues as Values;

pub(crate) fn values() -> Result<Values, String> {
    #[cfg(not(target_arch = "wasm32"))]
    return Ok(Values::new(crate::paths::config_dir()?));
    // Under names of the program's own: a page shares its storage with every page of its
    // origin.
    #[cfg(target_arch = "wasm32")]
    Ok(Values::new("blitfin."))
}

/// Where access tokens are kept: the system's keychain, or plain files in the settings
/// directory when `BLITFIN_SECRETS=file` asks for that (no keychain, or a scripted run).
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn secrets() -> Result<Box<dyn SecretStore>, String> {
    use platform::storage::{FileSecrets, KeychainSecrets};
    match std::env::var("BLITFIN_SECRETS").ok().as_deref() {
        None | Some("keychain") => Ok(Box::new(KeychainSecrets::new(crate::IDENTIFIER))),
        Some("file") => Ok(Box::new(FileSecrets::new(
            crate::paths::config_dir()?.join("secrets"),
        ))),
        Some(other) => Err(format!(
            "BLITFIN_SECRETS is {other:?}; it can be \"keychain\" or \"file\""
        )),
    }
}

/// In a page, its storage: there is nowhere better (docs/web.md).
#[cfg(target_arch = "wasm32")]
pub(crate) fn secrets() -> Result<Box<dyn SecretStore>, String> {
    Ok(Box::new(Values::new("blitfin.secret.")))
}

/// How much the pictures kept on disk may take, in bytes, when the program starts. At a few
/// tens of kilobytes a picture that is thousands of them.
#[cfg(not(target_arch = "wasm32"))]
const PICTURES_ON_DISK: u64 = 512 * 1024 * 1024;

/// Where pictures that were fetched are kept, to spare fetching them again. What earlier
/// runs kept is cut back to size once, out of the way.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn pictures(cx: &App) -> Result<Box<dyn BlobCache>, String> {
    use platform::storage::FileBlobs;
    let pictures = crate::paths::cache_dir()?.join("pictures");
    let kept = FileBlobs::new(&pictures);
    cx.spawn(async move |_| match kept.prune(PICTURES_ON_DISK).await {
        Ok(left) => log::info!("the picture cache holds {left} bytes"),
        Err(problem) => log::warn!("the picture cache could not be pruned: {problem}"),
    })
    .detach();
    Ok(Box::new(FileBlobs::new(pictures)))
}

/// Takes away the pictures kept on disk. Those in memory stay for as long as the program
/// runs.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) async fn forget_pictures() {
    let Ok(cache) = crate::paths::cache_dir() else {
        return;
    };
    let kept = platform::storage::FileBlobs::new(cache.join("pictures"));
    if let Err(problem) = kept.prune(0).await {
        log::warn!("the picture cache could not be cleared: {problem}");
    }
}

/// Those are the browser's own, and its to take away.
#[cfg(target_arch = "wasm32")]
pub(crate) async fn forget_pictures() {}

/// A browser keeps what it fetched by itself, and gives it again when asked: nothing is kept
/// a second time.
#[cfg(target_arch = "wasm32")]
pub(crate) fn pictures(_: &App) -> Result<Box<dyn BlobCache>, String> {
    use platform::storage::Stored;
    struct BrowsersOwn;
    impl BlobCache for BrowsersOwn {
        fn get<'a>(&'a self, _: &'a str) -> Stored<'a, Option<Vec<u8>>> {
            Box::pin(async { Ok(None) })
        }
        fn put<'a>(&'a self, _: &'a str, _: Vec<u8>) -> Stored<'a, ()> {
            Box::pin(async { Ok(()) })
        }
    }
    Ok(Box::new(BrowsersOwn))
}
