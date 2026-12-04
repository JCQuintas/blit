//! Pictures for the UI, without the UI: which size to ask a server for, a cache in front of the
//! asking, and the blur shown until a picture is there.
//!
//! What comes out are a picture's bytes as the server encoded them. Decoding is left to whoever
//! draws (GPUI does it off the UI thread), and so is keeping decoded pictures in memory.

pub mod blurhash;

use domain::{ImageKind, ItemId};
use platform::storage::BlobCache;
use std::future::Future;

/// The widths pictures are asked for in, in device pixels.
const WIDTHS: [u32; 8] = [120, 180, 240, 360, 480, 720, 1080, 1920];

/// The width to ask a server for, for a picture shown `shown` device pixels wide: the next of
/// a few fixed widths. Asking for the exact width would make every window size and every zoom
/// step a different picture to fetch and to keep.
pub fn request_width(shown: u32) -> u32 {
    let widest = WIDTHS[WIDTHS.len() - 1];
    WIDTHS
        .iter()
        .copied()
        .find(|width| *width >= shown)
        .unwrap_or(widest)
}

/// One picture at one size.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct ImageRequest {
    pub item: ItemId,
    pub kind: ImageKind,
    /// The server's tag for the picture: another picture has another tag.
    pub tag: String,
    /// One of the fixed widths; see [`request_width`].
    pub width: u32,
}

impl ImageRequest {
    /// `shown` is how wide the picture is drawn, in device pixels (its size times the
    /// display's scale).
    pub fn new(item: ItemId, kind: ImageKind, tag: impl Into<String>, shown: u32) -> Self {
        Self {
            item,
            kind,
            tag: tag.into(),
            width: request_width(shown),
        }
    }
}

/// The pictures of one server: fetched once, then served from a cache that outlives the run.
// ponytail: two requests for the same picture at the same moment both fetch it. Share the
// request in flight when a screen shows one picture twice.
pub struct Images<F> {
    /// Tells this server's pictures from another's in a shared cache: its id.
    server: String,
    cache: Box<dyn BlobCache>,
    fetch: F,
}

impl<F, Fetching> Images<F>
where
    F: Fn(ImageRequest) -> Fetching,
    Fetching: Future<Output = Result<Vec<u8>, String>>,
{
    /// `fetch` gets a picture from the server; `server` is the server's id.
    pub fn new(server: impl Into<String>, cache: Box<dyn BlobCache>, fetch: F) -> Self {
        Self {
            server: server.into(),
            cache,
            fetch,
        }
    }

    /// The encoded picture, from the cache when it is there. A cache that fails is only a
    /// cache that is not there: the picture is fetched, and the failure logged.
    pub async fn get(&self, request: &ImageRequest) -> Result<Vec<u8>, String> {
        let kind = match request.kind {
            ImageKind::Primary => "primary",
            ImageKind::Backdrop => "backdrop",
        };
        let key = format!(
            "image:{}:{}:{kind}:{}:{}",
            self.server, request.item.0, request.tag, request.width
        );
        match self.cache.get(&key).await {
            Ok(Some(picture)) => return Ok(picture),
            Ok(None) => {}
            Err(error) => log::warn!("the picture cache could not be read: {error}"),
        }
        let picture = (self.fetch)(request.clone()).await?;
        if let Err(error) = self.cache.put(&key, picture.clone()).await {
            log::warn!("a picture could not be kept: {error}");
        }
        Ok(picture)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use platform::storage::{MemoryStore, StorageError, Stored};
    use std::cell::RefCell;

    #[test]
    fn widths_go_up_to_the_next_fixed_one() {
        assert_eq!(request_width(0), 120);
        assert_eq!(request_width(120), 120);
        assert_eq!(request_width(121), 180);
        assert_eq!(request_width(300), 360);
        assert_eq!(request_width(1920), 1920);
        // Nothing wider is asked for; the server would not scale up anyway.
        assert_eq!(request_width(5000), 1920);
    }

    fn poster(item: &str, tag: &str, shown: u32) -> ImageRequest {
        ImageRequest::new(ItemId::from(item), ImageKind::Primary, tag, shown)
    }

    /// Answers with the request's own description and notes each one.
    fn fetcher(
        asked: &RefCell<Vec<ImageRequest>>,
    ) -> impl Fn(ImageRequest) -> std::future::Ready<Result<Vec<u8>, String>> {
        move |request| {
            let picture = format!("{}@{}", request.tag, request.width).into_bytes();
            asked.borrow_mut().push(request);
            std::future::ready(Ok(picture))
        }
    }

    #[test]
    fn a_picture_is_fetched_once_per_size_tag_kind_and_server() {
        let asked = RefCell::new(Vec::new());
        let images = Images::new("attic", Box::new(MemoryStore::new()), fetcher(&asked));
        let get = |request: &ImageRequest| block_on(images.get(request)).unwrap();

        assert_eq!(get(&poster("a", "t1", 200)), b"t1@240");
        // Shown a little wider or narrower, it is the same picture.
        assert_eq!(get(&poster("a", "t1", 230)), b"t1@240");
        assert_eq!(asked.borrow().len(), 1);

        // Another size, a changed picture, another kind and another item are other pictures.
        assert_eq!(get(&poster("a", "t1", 500)), b"t1@720");
        assert_eq!(get(&poster("a", "t2", 200)), b"t2@240");
        let mut backdrop = poster("a", "t1", 200);
        backdrop.kind = ImageKind::Backdrop;
        get(&backdrop);
        get(&poster("b", "t1", 200));
        assert_eq!(asked.borrow().len(), 5);
        for request in [poster("a", "t1", 500), poster("a", "t2", 200), backdrop] {
            get(&request);
        }
        assert_eq!(asked.borrow().len(), 5);
    }

    /// A cache shared by two servers, which is what one cache directory is.
    struct Shared<'a>(&'a MemoryStore);

    impl BlobCache for Shared<'_> {
        fn get<'a>(&'a self, key: &'a str) -> Stored<'a, Option<Vec<u8>>> {
            BlobCache::get(self.0, key)
        }

        fn put<'a>(&'a self, key: &'a str, bytes: Vec<u8>) -> Stored<'a, ()> {
            BlobCache::put(self.0, key, bytes)
        }
    }

    #[test]
    fn the_cache_outlives_the_run_and_keeps_servers_apart() {
        // Leaked so the boxes can hold it; a test's worth of bytes.
        let cache: &'static MemoryStore = Box::leak(Box::new(MemoryStore::new()));
        let asked = RefCell::new(Vec::new());
        let first = Images::new("attic", Box::new(Shared(cache)), fetcher(&asked));
        block_on(first.get(&poster("a", "t1", 200))).unwrap();

        // The next run, with the same cache: nothing is fetched.
        let again = Images::new("attic", Box::new(Shared(cache)), fetcher(&asked));
        block_on(again.get(&poster("a", "t1", 200))).unwrap();
        assert_eq!(asked.borrow().len(), 1);

        // Another server with an item of the same id and tag is asked for its own.
        let other = Images::new("cellar", Box::new(Shared(cache)), fetcher(&asked));
        block_on(other.get(&poster("a", "t1", 200))).unwrap();
        assert_eq!(asked.borrow().len(), 2);
    }

    /// A cache that only ever fails.
    struct Broken;

    impl BlobCache for Broken {
        fn get<'a>(&'a self, _: &'a str) -> Stored<'a, Option<Vec<u8>>> {
            Box::pin(async { Err(StorageError("the disk is gone".to_owned())) })
        }

        fn put<'a>(&'a self, _: &'a str, _: Vec<u8>) -> Stored<'a, ()> {
            Box::pin(async { Err(StorageError("the disk is gone".to_owned())) })
        }
    }

    #[test]
    fn a_failing_cache_costs_a_fetch_and_a_failing_fetch_is_the_answer() {
        let asked = RefCell::new(Vec::new());
        let images = Images::new("attic", Box::new(Broken), fetcher(&asked));
        assert_eq!(
            block_on(images.get(&poster("a", "t1", 200))).unwrap(),
            b"t1@240"
        );
        assert_eq!(
            block_on(images.get(&poster("a", "t1", 200))).unwrap(),
            b"t1@240"
        );
        assert_eq!(asked.borrow().len(), 2);

        let failing = Images::new("attic", Box::new(MemoryStore::new()), |_| {
            std::future::ready(Err("no route".to_owned()))
        });
        let answer = block_on(failing.get(&poster("a", "t1", 200)));
        assert_eq!(answer, Err("no route".to_owned()));
        // Nothing was kept for it: the next try asks again.
        assert_eq!(
            block_on(failing.get(&poster("a", "t1", 200))),
            Err("no route".to_owned())
        );
    }
}
