//! A Jellyfin server as the source of what is played.

use crate::{args::ServerArgs, paths};
use app::{Located, Opened, Pending, Source};
use domain::{ItemId, ItemKind, MediaItem, MediaKind, PlayerCapabilities, QueueItem};
use jellyfin::{ClientIdentity, ItemQuery, Jellyfin, NowPlaying, PlayMethod, Session, SortBy};
use platform::storage::{FileSecrets, FileValues, KeychainSecrets, KvStore, SecretStore};
use player::{
    LoadRequest,
    reporting::{Report, ReportKind},
};
use std::{
    cell::RefCell,
    collections::HashMap,
    path::Path,
    rc::Rc,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};
use store::{SignIn, Store};
use tokio::task::JoinHandle;

/// Where network requests run. The HTTP client needs a tokio runtime, and GPUI's executors are
/// not one, so the program keeps a small runtime of its own (plan D5) and hands requests over.
/// Cloning gives another handle to the same runtime.
#[derive(Clone)]
struct Network(Arc<NetworkThreads>);

struct NetworkThreads {
    runtime: tokio::runtime::Runtime,
    /// Reports on their way to the server, so that quitting can wait for the last one.
    sending: Mutex<Vec<JoinHandle<()>>>,
}

impl Network {
    fn new() -> Result<Self, String> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .thread_name("network")
            .enable_all()
            .build()
            .map_err(|error| format!("network threads: {error}"))?;
        Ok(Self(Arc::new(NetworkThreads {
            runtime,
            sending: Mutex::new(Vec::new()),
        })))
    }

    /// Runs `request` on the network threads. The result can be awaited from any executor.
    fn run<T, F>(&self, request: F) -> impl Future<Output = Result<T, String>> + use<T, F>
    where
        T: Send + 'static,
        F: Future<Output = Result<T, String>> + Send + 'static,
    {
        let running = self.0.runtime.spawn(request);
        async move {
            running
                .await
                .map_err(|error| format!("network task: {error}"))?
        }
    }

    /// Sends something nobody waits for an answer to.
    fn send(&self, report: impl Future<Output = ()> + Send + 'static) {
        let mut sending = self
            .0
            .sending
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        sending.retain(|report| !report.is_finished());
        sending.push(self.0.runtime.spawn(report));
    }

    /// Waits, at most `patience`, for what [`Network::send`] started. Blocks: for quitting only.
    fn finish(&self, patience: Duration) {
        let sending = std::mem::take(
            &mut *self
                .0
                .sending
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        );
        self.0.runtime.block_on(async {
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

/// The key the installation's id is kept under.
const DEVICE_ID: &str = "device-id";

/// The id this installation goes by on every server: made up on first use, then kept.
///
/// It has to differ between installations. A server ties a sign-in to the device id and drops a
/// device's earlier token when it signs in again, so two installations sharing an id would sign
/// each other out. It is random, and says nothing about the machine or its user.
async fn device_id(values: &dyn KvStore) -> Result<String, String> {
    let kept = values
        .get(DEVICE_ID)
        .await
        .map_err(|error| error.to_string())?;
    // Anything but an id of our own making is replaced, a damaged file included.
    if let Some(id) = kept.filter(|id| uuid::Uuid::parse_str(id).is_ok()) {
        return Ok(id);
    }
    let id = uuid::Uuid::new_v4().simple().to_string();
    values
        .set(DEVICE_ID, &id)
        .await
        .map_err(|error| error.to_string())?;
    Ok(id)
}

fn identity(device_id: String) -> ClientIdentity {
    ClientIdentity {
        client: "Blitfin".to_owned(),
        // ponytail: every installation shows up under the same name in the server's device
        // list. Use the machine's name once there is a setting to change it.
        device: "Blitfin".to_owned(),
        device_id,
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

/// Where access tokens are kept: the system's keychain, or plain files in the settings
/// directory when `BLITFIN_SECRETS=file` asks for that (no keychain, or a scripted run).
fn secrets(config: &Path) -> Result<Box<dyn SecretStore>, String> {
    match std::env::var("BLITFIN_SECRETS").ok().as_deref() {
        None | Some("keychain") => Ok(Box::new(KeychainSecrets::new(paths::IDENTIFIER))),
        Some("file") => Ok(Box::new(FileSecrets::new(config.join("secrets")))),
        Some(other) => Err(format!(
            "BLITFIN_SECRETS is {other:?}; it can be \"keychain\" or \"file\""
        )),
    }
}

/// How the user got in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Entry {
    /// With the sign-in kept from an earlier run.
    Kept,
    Password,
}

/// The sign-in kept for a user of that name on that server, if there is one.
async fn kept(
    store: &Store,
    server_id: &str,
    user: &str,
) -> platform::storage::Result<Option<Session>> {
    let servers = store.servers().await?;
    // The name as it was typed then. Whether a server tells "Ana" from "ana" is its business;
    // a name that does not match exactly just means signing in with the password once more.
    let saved = servers
        .iter()
        .filter(|server| server.id == server_id)
        .flat_map(|server| &server.users)
        .find(|saved| saved.name == user);
    let Some(saved) = saved else {
        return Ok(None);
    };
    let token = store.token(server_id, &saved.id).await?;
    Ok(token.map(|access_token| Session {
        user_id: saved.id.clone(),
        user_name: saved.name.clone(),
        server_id: server_id.to_owned(),
        access_token,
    }))
}

/// Gets in: with the kept sign-in while the server takes it, with the password otherwise, and
/// then that sign-in is kept. Runs where it is called, on the UI's executor, because the store's
/// futures cannot leave it; each request is handed to the network threads.
async fn sign_in(
    network: &Network,
    store: &Store,
    args: &ServerArgs,
    device_id: String,
) -> Result<(Jellyfin, Entry), String> {
    let fresh = || {
        Jellyfin::new(&args.address, identity(device_id.clone())).map_err(|error| error.to_string())
    };
    let client = fresh()?;
    let (mut client, server) = network
        .run(async move {
            let server = client
                .server_info()
                .await
                .map_err(|error| format!("asking the server who it is: {error}"))?;
            Ok((client, server))
        })
        .await?;

    let saved = kept(store, &server.id, &args.user)
        .await
        .unwrap_or_else(|error| {
            log::warn!("the kept sign-in could not be read: {error}");
            None
        });
    let refused = saved.is_some();
    if let Some(session) = saved {
        let user_id = session.user_id.clone();
        let accepted = network
            .run(async move {
                client.resume(session).map_err(|error| error.to_string())?;
                match client.check_session().await {
                    Ok(()) => Ok(Some(client)),
                    Err(jellyfin::Error::Unauthorized) => Ok(None),
                    Err(error) => Err(format!("checking the kept sign-in: {error}")),
                }
            })
            .await?;
        if let Some(client) = accepted {
            return Ok((client, Entry::Kept));
        }
        if let Err(error) = store.forget(&server.id, &user_id).await {
            log::warn!("the refused sign-in could not be removed: {error}");
        }
        // The next request must not carry the token that was just refused.
        client = fresh()?;
    }

    let password = args.password.clone().ok_or(if refused {
        "the server no longer takes the kept sign-in; the password goes in BLITFIN_PASSWORD"
    } else {
        "no sign-in is kept for this user; the password goes in BLITFIN_PASSWORD"
    })?;
    let user = args.user.clone();
    let client = network
        .run(async move {
            client
                .sign_in(&user, &password)
                .await
                .map_err(|error| format!("signing in: {error}"))?;
            Ok(client)
        })
        .await?;
    if let Some(session) = client.session() {
        let keeping = SignIn {
            server_id: server.id,
            address: args.address.clone(),
            server_name: server.name,
            user_id: session.user_id.clone(),
            user_name: session.user_name.clone(),
            token: session.access_token.clone(),
        };
        if let Err(error) = store.remember(&keeping).await {
            log::warn!("the sign-in could not be kept, so the password is needed again: {error}");
        }
    }
    Ok((client, Entry::Password))
}

/// Picks what to play: the first movie or episode by name, of those matching `wanted` if given.
async fn find(client: Arc<Jellyfin>, wanted: Option<String>) -> Result<MediaItem, String> {
    let found = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie, ItemKind::Episode],
            search: wanted.clone(),
            sort: Some(SortBy::Name),
            limit: Some(1),
            ..ItemQuery::default()
        })
        .await
        .map_err(|error| format!("looking for something to play: {error}"))?;
    found.items.into_iter().next().ok_or_else(|| match &wanted {
        Some(name) => format!("nothing on the server is called {name:?}"),
        None => "the server has no movies or episodes".to_owned(),
    })
}

/// Asks the server how to play `item`. Returns what the player takes, and what the server is to
/// be told about this playback from here on (position and pause are filled in per report).
async fn negotiate(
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

/// Tells the server about a playback. A failure is only noted: playback does not depend on it.
async fn tell(client: Arc<Jellyfin>, kind: ReportKind, playing: NowPlaying) {
    let sent = match kind {
        ReportKind::Started => client.report_started(&playing).await,
        ReportKind::Progress => client.report_progress(&playing).await,
        ReportKind::Stopped => client.report_stopped(&playing).await,
    };
    if let Err(error) = sent {
        log::warn!("could not tell the server about playback ({kind:?}): {error}");
    }
}

/// What is known once the server has answered. Shared with the futures handed to the window,
/// which run on the UI thread like everything else here.
#[derive(Default)]
struct Known {
    client: Option<Arc<Jellyfin>>,
    device_id: Option<String>,
    entry: Option<Entry>,
    /// Where the server says the user left off in each item, to start from there.
    left_off: HashMap<ItemId, Duration>,
    /// What to tell the server about each item it was asked how to play.
    playing: HashMap<ItemId, NowPlaying>,
    /// How the server delivers the item asked about last.
    method: Option<PlayMethod>,
}

/// A Jellyfin server, signed in to as one user, playing one item picked by name.
pub struct Server {
    network: Network,
    /// Taken by `open`.
    args: Option<ServerArgs>,
    address: String,
    max_bitrate: Option<u32>,
    known: Rc<RefCell<Known>>,
}

impl Server {
    pub fn new(args: ServerArgs) -> Result<Self, String> {
        Ok(Self {
            network: Network::new()?,
            address: args.address.clone(),
            max_bitrate: args.max_bitrate,
            args: Some(args),
            known: Rc::default(),
        })
    }
}

impl Source for Server {
    fn waiting(&self) -> String {
        format!("connecting to {}", self.address)
    }

    fn open(&mut self) -> Pending<Opened> {
        let (network, known, args) = (self.network.clone(), self.known.clone(), self.args.take());
        Box::pin(async move {
            let args = args.ok_or("the server was opened already")?;
            // The settings directory is read here, on the UI's executor: the store does its
            // file work on other threads, but its futures cannot leave this one.
            let config = paths::config_dir()?;
            let values = FileValues::new(&config);
            let device_id = device_id(&values).await?;
            known.borrow_mut().device_id = Some(device_id.clone());
            let store = Store::new(Box::new(values), secrets(&config)?);
            let (client, entry) = sign_in(&network, &store, &args, device_id).await?;
            let client = Arc::new(client);
            let item = network.run(find(client.clone(), args.item)).await?;
            let mut known = known.borrow_mut();
            known.client = Some(client);
            known.entry = Some(entry);
            known
                .left_off
                .insert(item.id.clone(), item.user_data.resume_position);
            Ok(Opened {
                title: item.name.clone(),
                item: QueueItem::new(item.id, MediaKind::Video, item.name),
            })
        })
    }

    fn locate(&mut self, item: &ItemId, capabilities: &PlayerCapabilities) -> Pending<Located> {
        let (client, start) = {
            let known = self.known.borrow();
            (
                known.client.clone(),
                known.left_off.get(item).copied().unwrap_or_default(),
            )
        };
        let Some(client) = client else {
            return Box::pin(std::future::ready(Err(
                "not signed in to the server yet".to_owned()
            )));
        };
        let negotiating = self.network.run(negotiate(
            client,
            item.clone(),
            capabilities.clone(),
            self.max_bitrate,
            start,
        ));
        let (known, item) = (self.known.clone(), item.clone());
        Box::pin(async move {
            let (request, playing) = negotiating.await?;
            let note = match playing.method {
                PlayMethod::DirectPlay => "as it is",
                PlayMethod::Transcode => "converted by the server",
            };
            let mut known = known.borrow_mut();
            known.method = Some(playing.method);
            known.playing.insert(item, playing);
            Ok(Located {
                request,
                note: Some(note.to_owned()),
            })
        })
    }

    fn report(&mut self, item: &ItemId, report: Report) {
        let mut known = self.known.borrow_mut();
        let (Some(client), Some(negotiated)) = (known.client.clone(), known.playing.get(item))
        else {
            return;
        };
        let playing = NowPlaying {
            position: report.position,
            paused: report.paused,
            ..negotiated.clone()
        };
        if report.kind == ReportKind::Stopped {
            known.playing.remove(item);
        }
        self.network.send(tell(client, report.kind, playing));
    }

    fn finish(&mut self) {
        self.network.finish(Duration::from_secs(3));
    }

    fn summary(&self) -> String {
        let known = self.known.borrow();
        format!(
            "method={:?} device={:?} entry={:?}",
            known.method, known.device_id, known.entry
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;
    use platform::storage::MemoryStore;

    #[test]
    fn an_installation_makes_up_its_id_once_and_keeps_it() {
        let installation = MemoryStore::new();
        let id = block_on(device_id(&installation)).unwrap();
        assert_eq!(id.len(), 32);
        assert!(id.chars().all(|character| character.is_ascii_hexdigit()));
        assert_eq!(block_on(device_id(&installation)).unwrap(), id);
        assert_eq!(
            block_on(KvStore::get(&installation, DEVICE_ID)).unwrap(),
            Some(id)
        );
    }

    #[test]
    fn two_installations_get_different_ids() {
        let (one, other) = (MemoryStore::new(), MemoryStore::new());
        assert_ne!(
            block_on(device_id(&one)).unwrap(),
            block_on(device_id(&other)).unwrap()
        );
    }

    #[test]
    fn a_damaged_id_is_replaced() {
        let installation = MemoryStore::new();
        block_on(KvStore::set(&installation, DEVICE_ID, "not an id\n")).unwrap();
        let id = block_on(device_id(&installation)).unwrap();
        assert!(uuid::Uuid::parse_str(&id).is_ok());
        assert_eq!(block_on(device_id(&installation)).unwrap(), id);
    }
}
