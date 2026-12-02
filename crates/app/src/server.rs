//! Talking to a Jellyfin server from the app.

use crate::args::ServerArgs;
use domain::{ItemId, ItemKind, MediaItem, MediaKind, PlayerCapabilities};
use jellyfin::{ClientIdentity, ItemQuery, Jellyfin, PlayMethod, SortBy};
use player::LoadRequest;
use std::sync::Arc;

/// Where network requests run. The HTTP client needs a tokio runtime, and GPUI's executors are
/// not one, so the app keeps a small runtime of its own (plan D5) and hands requests over.
pub struct Network(tokio::runtime::Runtime);

impl Network {
    pub fn new() -> Result<Self, String> {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("network")
            .enable_all()
            .build()
            .map(Self)
            .map_err(|error| format!("network threads: {error}"))
    }

    /// Runs `request` on the network threads. The result can be awaited from any executor.
    pub fn run<T, F>(&self, request: F) -> impl Future<Output = Result<T, String>> + use<T, F>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let running = self.0.spawn(request);
        async move {
            running
                .await
                .map_err(|error| format!("network task: {error}"))?
        }
    }
}

fn identity() -> ClientIdentity {
    ClientIdentity {
        client: "Blitfin".to_owned(),
        device: "Blitfin".to_owned(),
        // ponytail: one id for every installation. Generate one per installation and keep it
        // with the settings once the app has a place for settings.
        device_id: "blitfin-development".to_owned(),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

/// Signs in and picks what to play.
pub async fn connect(args: ServerArgs) -> Result<(Arc<Jellyfin>, MediaItem), String> {
    let mut client = Jellyfin::new(&args.address, identity()).map_err(|error| error.to_string())?;
    client
        .sign_in(&args.user, &args.password)
        .await
        .map_err(|error| format!("signing in: {error}"))?;
    let found = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie, ItemKind::Episode],
            search: args.item.clone(),
            sort: Some(SortBy::Name),
            limit: Some(1),
            ..ItemQuery::default()
        })
        .await
        .map_err(|error| format!("looking for something to play: {error}"))?;
    let item = found
        .items
        .into_iter()
        .next()
        .ok_or_else(|| match &args.item {
            Some(name) => format!("nothing on the server is called {name:?}"),
            None => "the server has no movies or episodes".to_owned(),
        })?;
    Ok((Arc::new(client), item))
}

/// Asks the server how to play `item` and turns the answer into what the player takes.
pub async fn negotiate(
    client: Arc<Jellyfin>,
    item: ItemId,
    capabilities: PlayerCapabilities,
    max_bitrate: Option<u32>,
) -> Result<(LoadRequest, PlayMethod), String> {
    let source = client
        .playback_source(&item, MediaKind::Video, &capabilities, max_bitrate)
        .await
        .map_err(|error| error.to_string())?;
    let url = source
        .url
        .parse()
        .map_err(|error| format!("address from the server: {error}"))?;
    let mut request = LoadRequest::new(url, MediaKind::Video);
    request.headers = source.headers;
    Ok((request, source.method))
}
