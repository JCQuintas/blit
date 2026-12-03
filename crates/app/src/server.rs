//! Talking to a Jellyfin server from the app.

use crate::args::ServerArgs;
use domain::{ItemId, ItemKind, MediaItem, MediaKind, PlayerCapabilities};
use jellyfin::{ClientIdentity, ItemQuery, Jellyfin, NowPlaying, SortBy};
use player::{LoadRequest, reporting::ReportKind};
use std::{
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use tokio::task::JoinHandle;

/// Where network requests run. The HTTP client needs a tokio runtime, and GPUI's executors are
/// not one, so the app keeps a small runtime of its own (plan D5) and hands requests over.
pub struct Network {
    runtime: tokio::runtime::Runtime,
    /// Reports on their way to the server, so that quitting can wait for the last one.
    sending: Mutex<Vec<JoinHandle<()>>>,
}

impl Network {
    pub fn new() -> Result<Self, String> {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("network")
            .enable_all()
            .build()
            .map(|runtime| Self {
                runtime,
                sending: Mutex::new(Vec::new()),
            })
            .map_err(|error| format!("network threads: {error}"))
    }

    /// Runs `request` on the network threads. The result can be awaited from any executor.
    pub fn run<T, F>(&self, request: F) -> impl Future<Output = Result<T, String>> + use<T, F>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let running = self.runtime.spawn(request);
        async move {
            running
                .await
                .map_err(|error| format!("network task: {error}"))?
        }
    }
}

impl Network {
    /// Sends something nobody waits for an answer to.
    pub fn send(&self, report: impl Future<Output = ()> + Send + 'static) {
        let mut sending = self.sending.lock().unwrap_or_else(PoisonError::into_inner);
        sending.retain(|report| !report.is_finished());
        sending.push(self.runtime.spawn(report));
    }

    /// Waits, at most `patience`, for what [`Network::send`] started. Blocks: for quitting only.
    pub fn finish(&self, patience: Duration) {
        let sending =
            std::mem::take(&mut *self.sending.lock().unwrap_or_else(PoisonError::into_inner));
        self.runtime.block_on(async {
            let all = async {
                for report in sending {
                    // A report that panicked has nothing more to wait for.
                    let _ = report.await;
                }
            };
            // Out of patience means quitting without the server knowing; it finds out by itself.
            let _ = tokio::time::timeout(patience, all).await;
        });
    }
}

/// Tells the server about a playback. A failure is only noted: playback does not depend on it.
pub async fn report(client: Arc<Jellyfin>, kind: ReportKind, playing: NowPlaying) {
    let sent = match kind {
        ReportKind::Started => client.report_started(&playing).await,
        ReportKind::Progress => client.report_progress(&playing).await,
        ReportKind::Stopped => client.report_stopped(&playing).await,
    };
    if let Err(error) = sent {
        // ponytail: stderr until the app has logging.
        eprintln!("could not tell the server about playback ({kind:?}): {error}");
    }
}

fn identity() -> ClientIdentity {
    ClientIdentity {
        client: "Blitfin".to_owned(),
        device: "Blitfin".to_owned(),
        // ponytail: one id for every installation. Signing in again from the same device id
        // makes the server drop that device's earlier token, so two running copies sign each
        // other out. Generate one per installation and keep it with the settings once the app
        // has a place for settings.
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

/// Asks the server how to play `item`. Returns what the player takes, and what the server is to
/// be told about this playback from here on (position and pause are filled in per report).
pub async fn negotiate(
    client: Arc<Jellyfin>,
    item: ItemId,
    capabilities: PlayerCapabilities,
    max_bitrate: Option<u32>,
    start: Duration,
) -> Result<(LoadRequest, NowPlaying), String> {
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
    request.start = start;
    let playing = NowPlaying {
        item,
        media_source_id: source.media_source_id,
        play_session_id: source.play_session_id,
        method: source.method,
        position: Duration::ZERO,
        paused: false,
    };
    Ok((request, playing))
}
