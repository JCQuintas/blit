//! A Jellyfin server as seen from this program: the threads its requests run on, signing in,
//! what is asked of it, and one of its items as something the player can play.

use crate::{
    answers::{Answers, Asked},
    args::ServerArgs,
    kept::{self, secrets},
    network::{self, Network},
    remote, tracks,
};
use app::{Drawn, Located, Numbered, Opened, Pending, Previews, Quality, Source};
use domain::{
    Details, ItemId, ItemKind, MediaItem, MediaKind, Page, PlayerCapabilities, QueueItem,
    Thumbnails, UserData,
};
use futures::channel::mpsc;
use images::ImageRequest;
use jellyfin::{
    ClientIdentity, CodeSignIn, Filters, Group, GroupId, GroupRepeat, GroupReport, ItemQuery,
    Jellyfin, Limit, NowPlaying, PlayMethod, PlaybackSource, ServerClock, ServerInfo, ServerTime,
    Session, SortBy, StreamChoice, Wanted,
};
use platform::storage::KvStore;
use player::{
    GroupAsk, GroupPlace, LoadRequest, SubMeta, SubtitleStart, Track, TrackId, TrackKind,
    reporting::{Report, ReportKind},
};
use std::{
    cell::RefCell,
    cmp::Reverse,
    collections::HashMap,
    rc::Rc,
    sync::{
        Arc, Mutex, PoisonError,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::Duration,
};
use store::{SignIn, Store};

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
    let id = random_id().simple().to_string();
    values
        .set(DEVICE_ID, &id)
        .await
        .map_err(|error| error.to_string())?;
    Ok(id)
}

#[cfg(not(target_arch = "wasm32"))]
fn random_id() -> uuid::Uuid {
    uuid::Uuid::new_v4()
}

/// A page has its browser throw the dice.
#[cfg(target_arch = "wasm32")]
fn random_id() -> uuid::Uuid {
    let mut dice = [0; 16];
    let thrown = web_sys::window()
        .and_then(|window| window.crypto().ok())
        .is_some_and(|crypto| crypto.get_random_values_with_u8_array(&mut dice).is_ok());
    if !thrown {
        // Every browser of this decade has them. Without, the time has to do.
        dice = (js_sys::Date::now().to_bits() as u128 * 0x9E37_79B9_7F4A_7C15).to_le_bytes();
    }
    uuid::Builder::from_random_bytes(dice).into_uuid()
}

/// The key the quality last chosen is kept under: a limit in bits per second, 0 for none.
const QUALITY: &str = "max-bitrate";
/// And the key for what was picked for each series, its audio and its subtitles (`tracks`).
const SERIES_TRACKS: &str = "series-tracks";
/// And the key for whether surround sound is handed to the audio device undecoded: `1` if so.
const PASSTHROUGH: &str = "audio-passthrough";
/// And the key for whether intros, credits and the like are skipped unasked: `1` if so.
const SKIPS: &str = "skip-segments";
/// And the key for whether what plays stays at its end, and what follows waits to be asked
/// for: `1` if so.
const WAITS: &str = "wait-at-end";
/// And the key for how far a step back or forward goes in what plays, in seconds.
const STEP: &str = "step-seconds";

/// The steps there are to pick from, in seconds, and the one the player takes unasked.
pub(crate) const STEPS: [u32; 4] = [5, 10, 15, 30];
const STEP_UNASKED: u32 = 10;

/// The limit an earlier run kept. Nothing kept, or nothing that is a limit, is no limit.
fn kept_limit(kept: Option<String>) -> u32 {
    kept.and_then(|text| text.trim().parse().ok()).unwrap_or(0)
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

/// What a page about one item shows.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub(crate) struct About {
    pub details: Details,
    /// A series' seasons, a season's episodes.
    pub inside: Vec<MediaItem>,
    /// The episode of a series or of a season that comes next for the user.
    pub next: Option<MediaItem>,
    /// What the server finds to be like it.
    pub alike: Vec<MediaItem>,
    /// What the item is in, from the nearest out: the library that holds it among them.
    pub within: Vec<ItemId>,
}

/// How the user got in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    /// With the sign-in kept from an earlier run.
    Kept,
    Password,
    /// With a code that somebody signed in elsewhere let in.
    Code,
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
/// then that sign-in is kept. Also says which server it is, by its id. Runs where it is called,
/// on the UI's executor, because the store's futures cannot leave it; each request is handed to
/// the network threads.
async fn sign_in(
    network: &Network,
    store: &Store,
    (address, user): (&str, &str),
    password: Option<&String>,
    device_id: String,
) -> Result<(Jellyfin, Entry, String), String> {
    let fresh =
        || Jellyfin::new(address, identity(device_id.clone())).map_err(|error| error.to_string());
    let client = fresh()?;
    let asking = async move {
        let server = client
            .server_info()
            .await
            .map_err(|error| format!("asking the server who it is: {error}"))?;
        Ok((client, server))
    };
    let (mut client, server) = network
        .run(network::within(network::FIRST_ANSWER_WITHIN, asking))
        .await?;

    let saved = kept(store, &server.id, user).await.unwrap_or_else(|error| {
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
            // Where the next start goes, if it was somebody else of late.
            if let Err(error) = store.used(&server.id, &user_id).await {
                log::warn!("the list of sign-ins could not be put in order: {error}");
            }
            return Ok((client, Entry::Kept, server.id));
        }
        if let Err(error) = store.forget(&server.id, &user_id).await {
            log::warn!("the refused sign-in could not be removed: {error}");
        }
        // The next request must not carry the token that was just refused.
        client = fresh()?;
    }

    let password = password.cloned().ok_or(if refused {
        "the server no longer takes the kept sign-in; the password goes in BLITFIN_PASSWORD"
    } else {
        "no sign-in is kept for this user; the password goes in BLITFIN_PASSWORD"
    })?;
    let user = user.to_owned();
    let client = network
        .run(async move {
            client
                .sign_in(&user, &password)
                .await
                .map_err(|error| format!("signing in: {error}"))?;
            Ok(client)
        })
        .await?;
    keep(store, address, &server, &client).await;
    Ok((client, Entry::Password, server.id))
}

/// Keeps a client's sign-in for the next run.
async fn keep(store: &Store, address: &str, server: &ServerInfo, client: &Jellyfin) {
    let Some(session) = client.session() else {
        return;
    };
    let keeping = SignIn {
        server_id: server.id.clone(),
        address: address.to_owned(),
        server_name: server.name.clone(),
        user_id: session.user_id.clone(),
        user_name: session.user_name.clone(),
        token: session.access_token.clone(),
    };
    if let Err(error) = store.remember(&keeping).await {
        log::warn!("the sign-in could not be kept, so it is needed again next time: {error}");
    }
}

/// What signing in starts from, however it is done: where requests run, what this
/// installation goes by, the limit on quality, and where sign-ins are kept.
struct Setup {
    network: Network,
    device_id: String,
    max_bitrate: u32,
    series_tracks: String,
    passthrough: bool,
    skips: bool,
    waits: bool,
    step: u32,
    store: Store,
}

impl Setup {
    /// To be awaited on the UI's executor: the settings directory is read here, and the
    /// store's futures cannot leave that executor. `limit` is the command line's on quality.
    async fn new(limit: Option<u32>) -> Result<Self, String> {
        let network = Network::new()?;
        let values = kept::values()?;
        let device_id = device_id(&values).await?;
        // What the command line says holds for this run; otherwise what was last picked.
        let max_bitrate = match limit {
            Some(limit) => limit,
            None => kept_limit(values.get(QUALITY).await.unwrap_or_else(|problem| {
                log::warn!("the quality chosen last time could not be read: {problem}");
                None
            })),
        };
        let series_tracks = values.get(SERIES_TRACKS).await.unwrap_or_else(|problem| {
            log::warn!("what was picked for each series could not be read: {problem}");
            None
        });
        let passthrough = values.get(PASSTHROUGH).await.unwrap_or_else(|problem| {
            log::warn!("what was chosen about passing sound through could not be read: {problem}");
            None
        });
        let skips = values.get(SKIPS).await.unwrap_or_else(|problem| {
            log::warn!("what was chosen about skipping intros could not be read: {problem}");
            None
        });
        // Neither is worth a word when it cannot be read: the player does as it does unasked.
        let waits = values.get(WAITS).await.ok().flatten();
        let step = values.get(STEP).await.ok().flatten();
        let step = step.and_then(|kept| kept.trim().parse().ok());
        let store = Store::new(Box::new(values), secrets()?);
        Ok(Self {
            network,
            device_id,
            max_bitrate,
            series_tracks: series_tracks.unwrap_or_default(),
            passthrough: passthrough.is_some_and(|kept| kept.trim() == "1"),
            skips: skips.is_some_and(|kept| kept.trim() == "1"),
            waits: waits.is_some_and(|kept| kept.trim() == "1"),
            step: step
                .filter(|step| STEPS.contains(step))
                .unwrap_or(STEP_UNASKED),
            store,
        })
    }

    /// The connection of a client that is signed in.
    fn connection(
        self,
        client: Jellyfin,
        entry: Entry,
        server_id: String,
    ) -> Result<Connection, String> {
        let user = client.session().map(|session| session.user_id.as_str());
        let answers = Arc::new(Answers::new(&server_id, user.unwrap_or_default()));
        Ok(Connection {
            network: self.network,
            client: Arc::new(client),
            server_id,
            entry,
            device_id: self.device_id,
            max_bitrate: Arc::new(AtomicU32::new(self.max_bitrate)),
            series_tracks: Arc::new(Mutex::new(self.series_tracks)),
            passthrough: Arc::new(AtomicBool::new(self.passthrough)),
            skips: Arc::new(AtomicBool::new(self.skips)),
            waits: Arc::new(AtomicBool::new(self.waits)),
            step: Arc::new(AtomicU32::new(self.step)),
            settings: Arc::new(kept::values()?),
            clock: Arc::default(),
            answers,
        })
    }
}

/// How often the server is asked whether a code has been let in.
const CODE_ASKED_EVERY: Duration = Duration::from_secs(2);

/// A sign-in with a code the server gave ("Quick Connect"), waiting for somebody who is
/// signed in to let it in by typing the code into a client of theirs.
pub(crate) struct ByCode {
    setup: Setup,
    address: String,
    server: ServerInfo,
    client: Jellyfin,
    waiting: CodeSignIn,
}

impl ByCode {
    /// Asks the server at `address` for a code. To be awaited on the UI's executor, like
    /// [`Connection::open`].
    pub(crate) async fn ask(address: &str, limit: Option<u32>) -> Result<Self, String> {
        let setup = Setup::new(limit).await?;
        let client = Jellyfin::new(address, identity(setup.device_id.clone()))
            .map_err(|error| error.to_string())?;
        let asking = async move {
            let server = client
                .server_info()
                .await
                .map_err(|error| format!("asking the server who it is: {error}"))?;
            let waiting = client.sign_in_code().await.map_err(|error| match error {
                jellyfin::Error::Unauthorized => {
                    "this server gives out no codes to sign in with".to_owned()
                }
                error => format!("asking the server for a code: {error}"),
            })?;
            Ok((client, server, waiting))
        };
        let asking = network::within(network::FIRST_ANSWER_WITHIN, asking);
        let (client, server, waiting) = setup.network.run(asking).await?;
        Ok(Self {
            setup,
            address: address.to_owned(),
            server,
            client,
            waiting,
        })
    }

    /// What is to be typed on a device that is signed in.
    pub(crate) fn code(&self) -> &str {
        &self.waiting.code
    }

    /// Waits until the code has been let in, asking the server every other second, and is
    /// signed in then; the sign-in is kept like any other. Dropped, it asks no more.
    pub(crate) async fn admitted(self) -> Result<Connection, String> {
        let Self {
            setup,
            address,
            server,
            mut client,
            waiting,
        } = self;
        loop {
            let asked = waiting.clone();
            let asking = async move {
                network::sleep(CODE_ASKED_EVERY).await;
                let in_now = client.sign_in_with_code(&asked).await;
                let in_now =
                    in_now
                        .map(|session| session.is_some())
                        .map_err(|error| match error {
                            // The server keeps a code for some minutes.
                            jellyfin::Error::NotFound => {
                                "the code was not let in in time; ask for another".to_owned()
                            }
                            error => format!("signing in with the code: {error}"),
                        })?;
                Ok((client, in_now))
            };
            let in_now;
            (client, in_now) = setup.network.run(asking).await?;
            if in_now {
                break;
            }
        }
        keep(&setup.store, &address, &server, &client).await;
        setup.connection(client, Entry::Code, server.id)
    }
}

/// What a user can put on an item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Mark {
    Watched,
    Favourite,
}

/// The server signed in to most recently from here, and the user who did: its address and
/// their name, the name empty when nobody is signed in to it any more. `None` when no server
/// is known at all.
async fn last_time(store: &Store) -> Result<Option<(String, String)>, String> {
    let servers = store.servers().await.map_err(|error| error.to_string())?;
    Ok(servers.first().map(|server| {
        let user = server.users.first().map(|user| user.name.clone());
        (server.address.clone(), user.unwrap_or_default())
    }))
}

/// Somebody who signed in from here and was not signed out: where, and as whom.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Kept {
    pub(crate) address: String,
    /// The server's name, to tell two of them apart.
    pub(crate) server: String,
    pub(crate) user: String,
}

/// Those, the server of last time first, and each server's latest user first. To be awaited
/// on the UI's executor, like [`Connection::open`].
pub(crate) async fn kept_sign_ins() -> Result<Vec<Kept>, String> {
    let store = Store::new(Box::new(kept::values()?), secrets()?);
    let servers = store.servers().await.map_err(|error| error.to_string())?;
    let kept = servers.into_iter().flat_map(|server| {
        let (address, name) = (server.address, server.name);
        server.users.into_iter().map(move |user| Kept {
            address: address.clone(),
            server: name.clone(),
            user: user.name,
        })
    });
    Ok(kept.collect())
}

/// Why there is no connection: who it was tried as, as far as that got, and what went wrong.
/// With no problem, nothing was tried: there is nobody to try as, and the user has to say.
pub(crate) struct Refused {
    pub(crate) who: Option<(String, String)>,
    pub(crate) problem: Option<String>,
}

/// A server someone is signed in to. Cloning gives another handle to the same connection.
#[derive(Clone)]
pub(crate) struct Connection {
    network: Network,
    client: Arc<Jellyfin>,
    /// The id the server gives itself.
    pub(crate) server_id: String,
    pub(crate) entry: Entry,
    pub(crate) device_id: String,
    /// The user's limit on quality in bits per second, zero for none. One for every handle:
    /// what is picked while one thing plays holds for the next.
    max_bitrate: Arc<AtomicU32>,
    /// What was picked for each series, its audio and its subtitles, as it is kept
    /// (`tracks`). One for every handle, like the limit.
    series_tracks: Arc<Mutex<String>>,
    /// Surround sound is to be handed to the audio device undecoded. One for every handle
    /// too.
    passthrough: Arc<AtomicBool>,
    /// Intros, credits and the like are skipped unasked. One for every handle too: chosen
    /// at the grid, it holds for what plays next.
    skips: Arc<AtomicBool>,
    /// What plays stays at its end, and what follows waits to be asked for. One for every
    /// handle too.
    waits: Arc<AtomicBool>,
    /// How far a step back or forward goes in what plays, in seconds. One for every handle
    /// too.
    step: Arc<AtomicU32>,
    /// Where what was picked is kept for the next run.
    settings: Arc<kept::Values>,
    /// The server's clock against this machine's, for what a group that watches together
    /// does at a moment (docs/decisions/0071). One for every handle.
    clock: Arc<Mutex<ServerClock>>,
    /// What the server answered to what the screens ask over and over, to show at once
    /// while it is asked again (docs/decisions/0072). One for every handle.
    answers: Arc<Answers>,
}

/// How long what was asked ahead holds: resting on the same card again within it asks
/// the server nothing.
const AHEAD_HOLDS: Duration = Duration::from_secs(60);

/// What home starts with: named rows, in the order they are shown.
pub(crate) type Shelves = Vec<(String, Vec<MediaItem>)>;

impl Asked<Shelves> {
    pub(crate) fn home() -> Self {
        Self::new("home".to_owned())
    }
}

impl Asked<About> {
    pub(crate) fn about(item: &ItemId) -> Self {
        Self::new(format!("about {}", item.0))
    }
}

impl Asked<Page<MediaItem>> {
    /// A page of what the server has, by all that was asked of it.
    pub(crate) fn listed(query: &ItemQuery) -> Self {
        Self::new(format!("listed {query:?}"))
    }
}

impl Asked<Option<ItemId>> {
    pub(crate) fn empty_playlists() -> Self {
        Self::new("the folder for playlists, if empty".to_owned())
    }
}

/// What is asked of the server about watching together (docs/decisions/0071).
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum GroupCall {
    /// Makes a group of this name, with this user in it.
    Start(String),
    Join(GroupId),
    Leave,
    /// Whether this member watches what the group plays. Where not, nobody waits for it.
    Follow(bool),
    /// Has the group play these, beginning with the one at `start`, from `from` in it.
    Play {
        items: Vec<ItemId>,
        start: usize,
        from: Duration,
    },
    /// Puts these into what the group has to play: after what plays now (`next`), or
    /// after everything. What plays plays on.
    Add {
        items: Vec<ItemId>,
        next: bool,
    },
    /// What the group has to play comes in an order that is drawn, or in its own again.
    Shuffle(bool),
    /// How the group goes on at an item's end, and at the end of all.
    Repeat(GroupRepeat),
    /// What the player asks of the group, and tells it.
    Ask(GroupAsk),
}

impl GroupCall {
    /// Whether somebody asked for it by hand, who is told when it did not work. The rest
    /// is said by the program for itself, and a log is where that failing goes.
    pub(crate) fn by_hand(&self) -> bool {
        !matches!(
            self,
            Self::Follow(_)
                | Self::Ask(GroupAsk::Waiting(_) | GroupAsk::Ready(_) | GroupAsk::Next(_))
        )
    }
}

fn lock(clock: &Mutex<ServerClock>) -> std::sync::MutexGuard<'_, ServerClock> {
    clock.lock().unwrap_or_else(PoisonError::into_inner)
}

fn server_time(clock: &Mutex<ServerClock>, local: web_time::Instant) -> Option<ServerTime> {
    lock(clock).to_server(local)
}

/// The limits on quality a user can pick among, best first, each by the size of picture
/// it is known by: nobody thinks of a video in bits a second (docs/decisions/0075). A
/// limit is how wide the picture is at most, in pixels, and the most bits a second, which
/// is what is kept and what tells one limit from another. The width is the size's own,
/// so that a film cut wide and low is still of its size. The bits are plenty for the
/// size, 40 million for 1080p: a file of that size plays as it is, and a bigger one is
/// converted to no more. The first is what the server has, untouched if the player can
/// play it.
// ponytail: one ladder for everything. Offer only what is below the item's own size when
// rows that change nothing get in the way.
const QUALITIES: [(&str, Option<u32>, Option<u32>); 5] = [
    ("Original", None, None),
    ("4K", Some(3840), Some(120_000_000)),
    ("1080p", Some(1920), Some(40_000_000)),
    ("720p", Some(1280), Some(8_000_000)),
    ("480p", Some(854), Some(3_000_000)),
];

/// What to offer when `in_use` is the limit: the ladder, and `in_use` in its place if it is
/// not on it, as one given on the command line may not be.
fn qualities(in_use: Option<u32>) -> Vec<Option<u32>> {
    let mut all: Vec<Option<u32>> = QUALITIES.iter().map(|(.., bits)| *bits).collect();
    if !all.contains(&in_use) {
        all.push(in_use);
    }
    all.sort_by_key(|limit| Reverse(limit.unwrap_or(u32::MAX)));
    all
}

/// What a limit goes by: the size of picture it is known by, and for one that is of no
/// size, as the command line's may be, the bits it is.
fn quality_name(limit: Option<u32>) -> String {
    let known = QUALITIES.iter().find(|(.., bits)| *bits == limit);
    match (known, limit) {
        (Some((name, ..)), _) => (*name).to_owned(),
        (None, Some(bits)) if bits % 1_000_000 == 0 => format!("Up to {} Mbps", bits / 1_000_000),
        (None, bits) => format!("Up to {:.1} Mbps", f64::from(bits.unwrap_or(0)) / 1e6),
    }
}

/// How wide a picture is at most under a limit: the width of the size it is known by, and
/// none for a limit that is of no size.
fn quality_width(limit: Option<u32>) -> Option<u32> {
    let known = QUALITIES.iter().find(|(.., bits)| *bits == limit);
    known.and_then(|(_, width, _)| *width)
}

impl Connection {
    /// Signs in to the server `args` names. To be awaited on the UI's executor: the settings
    /// directory is read here, and the store's futures cannot leave that executor.
    pub(crate) async fn open(args: &ServerArgs) -> Result<Self, Refused> {
        let mut who = args.who.clone();
        match Self::open_as(args, &mut who).await {
            Ok(Some(connection)) => Ok(connection),
            Ok(None) => Err(Refused { who, problem: None }),
            Err(problem) => Err(Refused {
                who,
                problem: Some(problem),
            }),
        }
    }

    /// `who` is filled in with who it is tried as, once that is known. `Ok(None)` when there
    /// is nobody to try as.
    async fn open_as(
        args: &ServerArgs,
        who: &mut Option<(String, String)>,
    ) -> Result<Option<Self>, String> {
        let setup = Setup::new(args.max_bitrate).await?;
        if who.is_none() {
            *who = last_time(&setup.store).await?;
        }
        let Some((address, user)) = who.clone().filter(|(_, user)| !user.is_empty()) else {
            return Ok(None);
        };
        let (client, entry, server_id) = sign_in(
            &setup.network,
            &setup.store,
            (&address, &user),
            args.password.as_ref(),
            setup.device_id.clone(),
        )
        .await?;
        Ok(Some(setup.connection(client, entry, server_id)?))
    }

    fn max_bitrate(&self) -> Option<u32> {
        Some(self.max_bitrate.load(Ordering::Relaxed)).filter(|bits| *bits > 0)
    }

    /// The user's limit on quality as the server is told it: the bits, and how wide the
    /// picture is at most.
    fn limit(&self) -> Limit {
        let bitrate = self.max_bitrate();
        Limit {
            bitrate,
            width: quality_width(bitrate),
        }
    }

    /// The limits on quality there are to pick from, the highest first, each by the name
    /// a list says, and which of them holds.
    pub(crate) fn qualities(&self) -> (Vec<String>, usize) {
        let (in_use, offered) = (self.max_bitrate(), qualities(self.max_bitrate()));
        let at = offered.iter().position(|limit| *limit == in_use);
        let names = offered.into_iter().map(quality_name).collect();
        (names, at.unwrap_or(0))
    }

    /// Takes the limit at `index` of those for what plays from now on.
    pub(crate) fn set_quality(&self, index: usize) {
        if let Some(limit) = qualities(self.max_bitrate()).get(index) {
            let bits = limit.unwrap_or(0);
            self.max_bitrate.store(bits, Ordering::Relaxed);
            self.keep(QUALITY, bits.to_string());
        }
    }

    /// Whether surround sound is handed to the audio device undecoded.
    pub(crate) fn passthrough(&self) -> bool {
        self.passthrough.load(Ordering::Relaxed)
    }

    /// The user chose that anew.
    pub(crate) fn set_passthrough(&self, on: bool) {
        self.passthrough.store(on, Ordering::Relaxed);
        self.keep(PASSTHROUGH, u8::from(on).to_string());
    }

    /// Whether what follows plays by itself when something ends.
    pub(crate) fn goes_on(&self) -> bool {
        !self.waits.load(Ordering::Relaxed)
    }

    /// The user chose that anew.
    pub(crate) fn set_goes_on(&self, on: bool) {
        self.waits.store(!on, Ordering::Relaxed);
        self.keep(WAITS, u8::from(!on).to_string());
    }

    /// How far a step back or forward goes in what plays, in seconds: one of [`STEPS`].
    pub(crate) fn step(&self) -> u32 {
        self.step.load(Ordering::Relaxed)
    }

    /// The user chose that anew.
    pub(crate) fn set_step(&self, seconds: u32) {
        self.step.store(seconds, Ordering::Relaxed);
        self.keep(STEP, seconds.to_string());
    }

    /// Takes away what is kept on this machine of the server's answers and its pictures.
    /// Nothing that was picked, and nobody's sign-in.
    pub(crate) fn clear_kept(&self) -> impl Future<Output = ()> + use<> {
        let answers = self.answers.clone();
        async move {
            answers.forget().await;
            kept::forget_pictures().await;
        }
    }

    /// One page of what the server has.
    /// The server's folder for playlists while it holds none for this user: no place to
    /// go, and not shown. `None` too where that could not be asked, and it is shown.
    pub(crate) fn empty_playlists(&self) -> impl Future<Output = Option<ItemId>> + use<> {
        let client = self.client.clone();
        let asking = self.network.run(async move {
            let empty = client.empty_playlists_folder().await;
            empty.map_err(|error| error.to_string())
        });
        let asking = self.keeping(Asked::empty_playlists(), asking);
        async move {
            asking.await.unwrap_or_else(|problem| {
                log::warn!("the folder for playlists could not be asked about: {problem}");
                None
            })
        }
    }

    pub(crate) fn items(
        &self,
        query: ItemQuery,
    ) -> impl Future<Output = Result<Page<MediaItem>, String>> + use<> {
        let client = self.client.clone();
        self.network.run(async move {
            client
                .items(&query)
                .await
                .map_err(|error| error.to_string())
        })
    }

    /// The same, of the kind a screen starts with: the answer is kept, for
    /// [`Connection::kept`] to have the next time.
    pub(crate) fn listed(
        &self,
        query: ItemQuery,
    ) -> impl Future<Output = Result<Page<MediaItem>, String>> + use<> {
        self.keeping(Asked::listed(&query), self.items(query))
    }

    /// What the server said to `asked` the last time, if that is kept: there at once, to
    /// show while the server is asked again (docs/decisions/0072). To be awaited on the
    /// UI's executor.
    pub(crate) fn kept<T: serde::de::DeserializeOwned>(
        &self,
        asked: Asked<T>,
    ) -> impl Future<Output = Option<T>> + use<T> {
        let answers = self.answers.clone();
        async move { answers.kept(&asked).await }
    }

    /// Whether `asked` was answered so lately that asking ahead once more brings nothing.
    pub(crate) fn asked_lately<T>(&self, asked: &Asked<T>) -> bool {
        self.answers.newer_than(asked, AHEAD_HOLDS)
    }

    /// `asking`, with what it answers kept as the answer to `asked`. To be awaited on the
    /// UI's executor, as all of these are.
    fn keeping<T: serde::Serialize, F: Future<Output = Result<T, String>>>(
        &self,
        asked: Asked<T>,
        asking: F,
    ) -> impl Future<Output = Result<T, String>> + use<T, F> {
        let answers = self.answers.clone();
        async move {
            let answer = asking.await?;
            answers.keep(&asked, &answer).await;
            Ok(answer)
        }
    }

    /// Cuts what earlier runs kept of the server's answers back to size.
    pub(crate) fn tidy(&self) -> impl Future<Output = ()> + use<> {
        let answers = self.answers.clone();
        async move { answers.tidy().await }
    }

    /// What a home screen starts with, as named rows in the order they are shown: what the
    /// user left in the middle, the episodes that come next in the series they are watching,
    /// and what is newest in each library. A row may be empty.
    pub(crate) fn home(&self) -> impl Future<Output = Result<Shelves, String>> + use<> {
        /// As many as fit in a row or two.
        const SHELF: usize = 12;
        let client = self.client.clone();
        let asking = self.network.run(async move {
            // Side by side: none waits for another's answer.
            let top = ItemQuery::default();
            let (resume, next_up, top) = futures::join!(
                client.resume_items(SHELF),
                client.next_up(SHELF),
                client.items(&top),
            );
            let mut shelves = vec![
                (
                    crate::browse::GOING_ON[0].to_owned(),
                    resume.map_err(|error| error.to_string())?,
                ),
                (
                    crate::browse::GOING_ON[1].to_owned(),
                    next_up.map_err(|error| error.to_string())?,
                ),
            ];
            // The libraries are what the server lists at the top that is a plain folder; its
            // own folder for playlists is not one of them.
            let mut libraries = top.map_err(|error| error.to_string())?.items;
            libraries.retain(|library| library.kind == ItemKind::Folder);
            let latest = libraries
                .iter()
                .map(|library| client.latest(&library.id, SHELF));
            let latest = futures::future::join_all(latest).await;
            for (library, latest) in libraries.iter().zip(latest) {
                match latest {
                    Ok(latest) => shelves.push((format!("Latest in {}", library.name), latest)),
                    // Home does without it.
                    Err(error) => {
                        log::warn!("what is new in a library could not be listed: {error}")
                    }
                }
            }
            Ok(shelves)
        });
        self.keeping(Asked::home(), asking)
    }

    /// One item in full, and no more: what home's top says of the card the selection
    /// rests on.
    pub(crate) fn details(
        &self,
        item: ItemId,
    ) -> impl Future<Output = Result<Details, String>> + use<> {
        let client = self.client.clone();
        self.network.run(async move {
            client
                .details(&item)
                .await
                .map_err(|error| error.to_string())
        })
    }

    /// One item in full, with what is in it if it is a series or a season, the episode
    /// that comes next if it is a series, and what the server finds to be like it. Without
    /// the rest the first still stands.
    pub(crate) fn about(
        &self,
        item: ItemId,
    ) -> impl Future<Output = Result<About, String>> + use<> {
        /// As many as fit in a row or two.
        const ALIKE: usize = 12;
        let client = self.client.clone();
        let asked = Asked::about(&item);
        let asking = self.network.run(async move {
            // Side by side, what does not hang on what kind of thing it is.
            let (details, within, alike) = futures::join!(
                client.details(&item),
                client.within(&item),
                client.similar(&item, ALIKE),
            );
            let details = details.map_err(|error| error.to_string())?;
            let kind = details.item.kind;
            let mut about = About {
                details,
                inside: Vec::new(),
                next: None,
                alike: Vec::new(),
                within: Vec::new(),
            };
            match within {
                Ok(within) => about.within = within,
                Err(error) => log::warn!("what an item is in could not be asked: {error}"),
            }
            match alike {
                Ok(alike) => about.alike = alike,
                Err(error) => log::warn!("what is like an item could not be listed: {error}"),
            }
            // And then what does, side by side too.
            let inside = async {
                let query = ItemQuery {
                    parent: Some(item.clone()),
                    ..ItemQuery::default()
                };
                match kind {
                    ItemKind::Series | ItemKind::Season => Some(client.items(&query).await),
                    _ => None,
                }
            };
            let next = async {
                match kind {
                    ItemKind::Series => Some(client.next_in(&item).await),
                    _ => None,
                }
            };
            let (inside, next) = futures::join!(inside, next);
            match inside {
                Some(Ok(inside)) => about.inside = inside.items,
                Some(Err(error)) => log::warn!("what is in an item could not be listed: {error}"),
                None => {}
            }
            // A season goes on with the first of its episodes not seen yet; one seen whole
            // begins again.
            if kind == ItemKind::Season {
                let unseen = |episode: &&MediaItem| !episode.user_data.played;
                let episodes = &about.inside;
                about.next = episodes.iter().find(unseen).or(episodes.first()).cloned();
            }
            match next {
                Some(Ok(next)) => about.next = next,
                Some(Err(error)) => log::warn!("what comes next of a series is not known: {error}"),
                None => {}
            }
            // The server names nothing after the last episode: the series begins again.
            if kind == ItemKind::Series && about.next.is_none() {
                let first = ItemQuery {
                    parent: Some(item.clone()),
                    recursive: true,
                    kinds: vec![ItemKind::Episode],
                    // An episode's sort name starts with both its numbers.
                    sort: Some(SortBy::Name),
                    limit: Some(1),
                    ..ItemQuery::default()
                };
                match client.items(&first).await {
                    Ok(first) => about.next = first.items.into_iter().next(),
                    Err(error) => log::warn!("a series' first episode is not known: {error}"),
                }
            }
            Ok(about)
        });
        self.keeping(asked, asking)
    }

    /// The genres and the years that occur in a library or folder.
    pub(crate) fn filters(
        &self,
        parent: ItemId,
    ) -> impl Future<Output = Result<Filters, String>> + use<> {
        let client = self.client.clone();
        self.network.run(async move {
            let filters = client.filters(&parent).await;
            filters.map_err(|error| error.to_string())
        })
    }

    /// Marks an item watched or not (`Mark::Watched`), or a favourite or not. Returns what
    /// the server then has for it.
    pub(crate) fn mark(
        &self,
        item: ItemId,
        mark: Mark,
        on: bool,
    ) -> impl Future<Output = Result<UserData, String>> + use<> {
        let client = self.client.clone();
        self.network.run(async move {
            let marked = match mark {
                Mark::Watched => client.set_played(&item, on).await,
                Mark::Favourite => client.set_favorite(&item, on).await,
            };
            marked.map_err(|error| error.to_string())
        })
    }

    /// The first movie or episode by name, of those matching `wanted` if given.
    pub(crate) async fn find(&self, wanted: Option<String>) -> Result<MediaItem, String> {
        let query = ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie, ItemKind::Episode],
            search: wanted.clone(),
            sort: Some(SortBy::Name),
            limit: Some(1),
            ..ItemQuery::default()
        };
        let found = self
            .items(query)
            .await
            .map_err(|error| format!("looking for something to play: {error}"))?;
        found.items.into_iter().next().ok_or_else(|| match &wanted {
            Some(name) => format!("nothing on the server is called {name:?}"),
            None => "the server has no movies or episodes".to_owned(),
        })
    }

    /// One picture, as the server encodes it.
    pub(crate) fn image(
        &self,
        request: ImageRequest,
    ) -> impl Future<Output = Result<Vec<u8>, String>> + use<> {
        let client = self.client.clone();
        // For looking at what is shown while a picture is on its way: BLITFIN_SLOW_PICTURES
        // holds every picture back by that many milliseconds.
        let held_back = std::env::var("BLITFIN_SLOW_PICTURES")
            .ok()
            .and_then(|millis| millis.parse().ok())
            .map(Duration::from_millis);
        self.network.run(async move {
            if let Some(held_back) = held_back {
                network::sleep(held_back).await;
            }
            client
                .image(&request.item, request.kind, &request.tag, request.width)
                .await
                .map_err(|error| error.to_string())
        })
    }

    /// Ends this sign-in: the server is told, and what was kept of it here is forgotten. To be
    /// awaited on the UI's executor. Gives back the server's address and the user's name, for
    /// offering to sign in again.
    pub(crate) async fn sign_out(&self) -> (String, String) {
        let session = self.client.session().cloned();
        let client = self.client.clone();
        let told = self
            .network
            .run(async move { client.sign_out().await.map_err(|error| error.to_string()) });
        if let Err(problem) = told.await {
            log::warn!("the server could not be told about signing out: {problem}");
        }
        let forgotten = async {
            let store = Store::new(Box::new(kept::values()?), secrets()?);
            let user = session.as_ref().map(|session| session.user_id.as_str());
            store
                .forget(&self.server_id, user.unwrap_or_default())
                .await
                .map_err(|error| error.to_string())
        };
        if let Err(problem) = forgotten.await {
            log::warn!("the kept sign-in could not be removed: {problem}");
        }
        // Nor does what the server said to them stay behind.
        self.answers.forget().await;
        self.who()
    }

    /// The server's address and the name of who is signed in.
    pub(crate) fn who(&self) -> (String, String) {
        let user = self.client.session().map(|session| &session.user_name);
        let user = user.cloned().unwrap_or_default();
        (self.client.base_url().to_owned(), user)
    }

    /// Whether what a server knows as an intro, credits and the like is skipped unasked.
    pub(crate) fn skips(&self) -> bool {
        self.skips.load(Ordering::Relaxed)
    }

    /// The user chose that anew.
    pub(crate) fn set_skips(&self, on: bool) {
        self.skips.store(on, Ordering::Relaxed);
        self.keep(SKIPS, u8::from(on).to_string());
    }

    /// Keeps something that was picked for the next run. Nobody waits for that but the end
    /// of the program ([`Connection::finish`]).
    pub(crate) fn keep(&self, key: &'static str, value: String) {
        let settings = self.settings.clone();
        self.network.send(async move {
            let keep = move || {
                let kept = settings.set_now(key, &value);
                kept.map_err(|problem| problem.to_string())
            };
            if let Err(problem) = network::blocking(keep).await {
                log::warn!("what was picked ({key}) was not kept: {problem}");
            }
        });
    }

    /// The groups there are to watch with.
    pub(crate) fn groups(&self) -> impl Future<Output = Result<Vec<Group>, String>> + use<> {
        let client = self.client.clone();
        self.network
            .run(async move { client.groups().await.map_err(|error| error.to_string()) })
    }

    /// Asks the server for something about watching together.
    pub(crate) fn group(
        &self,
        call: GroupCall,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let (client, clock) = (self.client.clone(), self.clock.clone());
        self.network.run(async move {
            // Where this member is, with the moment by the server's clock: taken first, if
            // it never was.
            let report = async |place: GroupPlace| -> jellyfin::Result<GroupReport> {
                let read = || server_time(&clock, place.at);
                let at = match read() {
                    Some(at) => at,
                    None => {
                        let sample = client.clock_sample().await?;
                        lock(&clock).record(sample);
                        read().ok_or(jellyfin::Error::NotFound)?
                    }
                };
                Ok(GroupReport {
                    at,
                    position: place.position,
                    playing: place.playing,
                    entry: place.entry,
                })
            };
            let done = match call {
                GroupCall::Start(name) => client.new_group(&name).await,
                GroupCall::Join(group) => client.join_group(group).await,
                GroupCall::Leave => client.leave_group().await,
                GroupCall::Follow(watches) => client.group_follow(watches).await,
                GroupCall::Play { items, start, from } => {
                    client.group_play(&items, start, from).await
                }
                GroupCall::Add { items, next } => client.group_add(&items, next).await,
                GroupCall::Shuffle(shuffled) => client.group_shuffle(shuffled).await,
                GroupCall::Repeat(repeat) => client.group_repeat(repeat).await,
                GroupCall::Ask(GroupAsk::Play) => client.group_unpause().await,
                GroupCall::Ask(GroupAsk::Pause) => client.group_pause().await,
                GroupCall::Ask(GroupAsk::Seek(to)) => client.group_seek(to).await,
                GroupCall::Ask(GroupAsk::Next(entry)) => client.group_next(entry).await,
                GroupCall::Ask(GroupAsk::Previous(entry)) => client.group_previous(entry).await,
                GroupCall::Ask(GroupAsk::Waiting(place)) => match report(place).await {
                    Ok(report) => client.group_waiting(report).await,
                    Err(problem) => Err(problem),
                },
                GroupCall::Ask(GroupAsk::Ready(place)) => match report(place).await {
                    Ok(report) => client.group_ready(report).await,
                    Err(problem) => Err(problem),
                },
                // Asked for inside the player, as another client's remote does: from the
                // start, which is where such a thing begins when nobody says otherwise.
                GroupCall::Ask(GroupAsk::Queue { items, start }) => {
                    let items: Vec<ItemId> = items.into_iter().map(|item| item.item_id).collect();
                    client.group_play(&items, start, Duration::ZERO).await
                }
            };
            done.map_err(|error| error.to_string())
        })
    }

    /// Leaves the group with nobody waiting for that to be done: for when whoever watched
    /// goes, or the program does, which waits a moment for it as for the last reports.
    pub(crate) fn leave_group(&self) {
        let client = self.client.clone();
        self.network.send(async move {
            if let Err(problem) = client.leave_group().await {
                log::warn!("the group was not left: {problem}");
            }
        });
    }

    /// Asks the server what time it is, which is how what a group does at a moment gets
    /// its moment here, and tells the server how long a word takes to get to this member.
    pub(crate) fn take_time(&self) -> impl Future<Output = Result<(), String>> + use<> {
        let (client, clock) = (self.client.clone(), self.clock.clone());
        self.network.run(async move {
            let sample = client.clock_sample().await;
            let sample = sample.map_err(|error| error.to_string())?;
            let way = {
                let mut clock = lock(&clock);
                clock.record(sample);
                clock.round_trip().unwrap_or_default() / 2
            };
            client
                .group_ping(way)
                .await
                .map_err(|error| error.to_string())
        })
    }

    /// When on this machine's clock the server's shows `at`. `None` until the server's
    /// time was taken.
    pub(crate) fn local(&self, at: ServerTime) -> Option<web_time::Instant> {
        lock(&self.clock).to_local(at)
    }

    /// What the server's clock shows now, as far as that is known.
    pub(crate) fn server_now(&self) -> Option<ServerTime> {
        server_time(&self.clock, web_time::Instant::now())
    }

    /// Starts listening for what other clients ask of this one, and tells the server that it
    /// can be asked. What they ask comes out of the receiver; dropping it ends the listening.
    pub(crate) fn listen(&self) -> mpsc::UnboundedReceiver<remote::Heard> {
        let (asked, commands) = mpsc::unbounded();
        // Not among what `finish` waits for: this runs until nobody listens.
        self.network
            .keep_up(remote::listen(self.client.clone(), asked));
        commands
    }

    /// Waits a moment for what is still on its way to the server, such as the report that
    /// playback stopped. Blocks: for when the program ends.
    pub(crate) fn finish(&self) {
        self.network.finish(Duration::from_secs(3));
    }
}

/// Asks the server how to play `item`. Returns what the player takes, and what the server is to
/// be told about this playback from here on (position and pause are filled in per report).
async fn negotiate(
    client: Arc<Jellyfin>,
    item: ItemId,
    capabilities: PlayerCapabilities,
    limit: Limit,
    start: Duration,
    mut wanted: tracks::Choice,
    picked: Option<Wanted>,
) -> Result<(LoadRequest, Agreed), String> {
    let ask = async |streams: Option<&Wanted>| {
        let (kind, can) = (MediaKind::Video, &capabilities);
        let asked = client.playback_source_with(&item, kind, can, limit, streams);
        asked.await.map_err(|error| error.to_string())
    };
    // What small pictures there are of it is asked alongside. Playback does without them.
    let (source, thumbnails) =
        futures::future::join(ask(picked.as_ref()), client.thumbnails(&item)).await;
    let mut source = source?;
    // A conversion has one audio stream in it, and subtitles that are pictures only where
    // they are drawn into its own. Where somebody picked a language for the series and the
    // server did otherwise, it is asked again, for that. What was picked for this very
    // item goes before that.
    let picked = picked.unwrap_or_default();
    let streams = Wanted {
        source: source.media_source_id.clone(),
        audio: picked
            .audio
            .or_else(|| other_audio(&wanted, &source, capabilities.picks_no_tracks)),
        subtitles: picked.subtitles.or_else(|| other_drawn(&wanted, &source)),
    };
    if (streams.audio, streams.subtitles) != (picked.audio, picked.subtitles) {
        source = ask(Some(&streams)).await?;
    }
    if picked.subtitles.is_some() {
        wanted.subtitles = None;
    }
    let thumbnails = thumbnails
        .inspect_err(|error| {
            log::warn!("an item's small pictures could not be asked about: {error}")
        })
        .ok()
        .and_then(|mut by_source| by_source.remove(&source.media_source_id));
    let url = source
        .url
        .parse()
        .map_err(|error| format!("address from the server: {error}"))?;
    let mut request = LoadRequest::new(url, MediaKind::Video);
    request.headers = std::mem::take(&mut source.headers);
    request.start = start;
    // A file played as it is starts with the tracks the server picks for this user, not
    // with the ones the file marks. A conversion has the server's pick in it.
    if source.method == PlayMethod::DirectPlay {
        request.audio_track = source.audio_track.map(|track| TrackId(track.into()));
        request.subtitle_track = source.subtitle_track.map_or(SubtitleStart::Off, |track| {
            SubtitleStart::Track(TrackId(track.into()))
        });
    } else {
        // Its subtitles are files beside it, of which the one that is on says so itself,
        // or are in its picture. Left to the player, the track that was on in what it
        // played before would be on again, beside those in the picture.
        request.subtitle_track = SubtitleStart::Off;
    }
    // Unless somebody picked otherwise for the series this is of. For a conversion that is
    // its subtitles, which come as files beside it; its audio was asked for above.
    start_with(&wanted, &mut source, &mut request);
    request.external_subtitles = source
        .subtitles
        .into_iter()
        .filter_map(|file| {
            // Playback does without a subtitle file whose address makes no sense. The address
            // itself is not for the log.
            let url = file
                .url
                .parse()
                .inspect_err(|error| log::warn!("a subtitle file's address: {error}"))
                .ok()?;
            let meta = SubMeta {
                title: file.title,
                language: file.language,
                selected: file.on,
            };
            Some((url, meta))
        })
        .collect();
    let playing = NowPlaying {
        item,
        media_source_id: source.media_source_id,
        play_session_id: source.play_session_id,
        method: source.method,
        position: Duration::ZERO,
        paused: false,
        audio_stream: None,
        subtitle_stream: None,
    };
    let agreed = Agreed {
        playing,
        audio: source.audio_streams,
        subtitles: source.subtitle_streams,
        audio_choices: source.audio_choices,
        drawn_choices: source.drawn_choices,
        drawn: source.drawn,
        picks_no_tracks: capabilities.picks_no_tracks,
        thumbnails,
    };
    Ok((request, agreed))
}

/// The audio stream the server is to be asked anew for: the first in the language somebody
/// picked for the series, where what plays has another. `None` for a file played as it is,
/// which has them all for the player to pick among; unless the player picks none (`fixed`,
/// [`PlayerCapabilities::picks_no_tracks`]) and plays the first audio whatever it is told.
fn other_audio(wanted: &tracks::Choice, source: &PlaybackSource, fixed: bool) -> Option<i32> {
    let wanted = wanted.audio.as_deref()?;
    let same =
        |said: &Option<String>| said.as_deref().and_then(tracks::word).as_deref() == Some(wanted);
    let has_all = source.method == PlayMethod::DirectPlay && !fixed;
    if has_all || source.audio_languages.first().is_some_and(same) {
        return None;
    }
    let mut offered = source.audio_choices.iter();
    let found = offered.find(|choice| same(&choice.language));
    found.map(|choice| choice.stream)
}

/// The subtitles a conversion is to be asked for anew with, where what somebody picked for
/// the series says otherwise than the server did: the first of those it can only draw into
/// its picture that are in the language picked, where none in it comes as a file; or none
/// (-1), where it draws some in that nobody picked. `None` for a file played as it is, whose
/// player draws them all.
fn other_drawn(wanted: &tracks::Choice, source: &PlaybackSource) -> Option<i32> {
    let wanted = wanted.subtitles.as_ref()?;
    let same = |said: &Option<String>| {
        wanted.is_some() && said.as_deref().and_then(tracks::word) == *wanted
    };
    // None wanted, or some the player takes: nothing is to be in the picture.
    if wanted.is_none() || source.subtitle_languages.iter().any(same) {
        return source.drawn.map(|_| -1);
    }
    let mut offered = source.drawn_choices.iter();
    let found = offered.find(|choice| same(&choice.language))?.stream;
    (source.drawn != Some(found)).then_some(found)
}

/// Starts what plays with what somebody picked for its series: the audio in that language,
/// the subtitles in theirs, or none. What it does not have leaves the server's pick
/// standing. To be called before the subtitle files are handed on: which of them is on is
/// changed here. A conversion has one audio track, which [`other_audio`] sees to, and its
/// subtitles as files, or else in its picture, which [`other_drawn`] sees to.
// ponytail: by language alone. Two tracks of one language, as with a commentary, are the
// first of them. Tell tracks by their titles when somebody misses that.
fn start_with(wanted: &tracks::Choice, source: &mut PlaybackSource, request: &mut LoadRequest) {
    let place = |languages: &[Option<String>], wanted: &str| {
        let same = |said: &Option<String>| {
            said.as_deref().and_then(tracks::word).as_deref() == Some(wanted)
        };
        languages.iter().position(same)
    };
    // A player counts the tracks of a kind from 1.
    let track = |at: usize| i64::try_from(at + 1).ok().map(TrackId);
    let audio = wanted.audio.as_deref();
    if let Some(at) = audio.and_then(|wanted| place(&source.audio_languages, wanted)) {
        request.audio_track = track(at).or(request.audio_track);
    }
    let Some(subtitles) = &wanted.subtitles else {
        return;
    };
    let at = subtitles
        .as_deref()
        .and_then(|wanted| place(&source.subtitle_languages, wanted));
    if subtitles.is_some() && at.is_none() {
        return;
    }
    // Those inside the file come first, then the files of their own.
    let files = source.subtitles.len();
    let inside = source.subtitle_languages.len().saturating_sub(files);
    request.subtitle_track = match at.filter(|at| *at < inside).and_then(track) {
        Some(track) => SubtitleStart::Track(track),
        None => SubtitleStart::Off,
    };
    for (index, file) in source.subtitles.iter_mut().enumerate() {
        file.on = at == Some(inside + index);
    }
}

/// What was agreed with the server about one item: what it is told as the item plays, and
/// its numbers for the tracks the player finds, in the player's order of them.
#[derive(Clone)]
struct Agreed {
    playing: NowPlaying,
    audio: Vec<i32>,
    subtitles: Vec<i32>,
    /// Every audio stream the item has, whichever of them plays.
    audio_choices: Vec<StreamChoice>,
    /// The subtitles the server can only draw into the picture of this conversion, and the
    /// ones of them it does.
    drawn_choices: Vec<StreamChoice>,
    drawn: Option<i32>,
    /// The player picks no tracks inside a file ([`PlayerCapabilities::picks_no_tracks`]).
    picks_no_tracks: bool,
    /// The small pictures the server has of the media source that plays.
    thumbnails: Option<Thumbnails>,
}

impl Agreed {
    /// Whether other audio than what plays is had by asking the server again: so of a
    /// conversion, which has one audio stream in it, and of anything a player plays that
    /// picks no tracks.
    fn audio_is_the_servers(&self) -> bool {
        self.playing.method == PlayMethod::Transcode || self.picks_no_tracks
    }
}

/// The server's number for a track of the player's, which counts those of a kind from 1.
fn stream_of(numbers: &[i32], TrackId(track): TrackId) -> Option<i32> {
    let at = usize::try_from(track - 1).ok()?;
    numbers.get(at).copied()
}

/// What the server's number for a stream is to the player's window: for audio that is the
/// server's to deliver one of the streams it can be asked for with, and so for subtitles it
/// can only draw into the picture; otherwise a track of the player's.
fn numbered(agreed: &Agreed, kind: TrackKind, number: i32) -> Option<Numbered> {
    let track = |numbers: &[i32]| {
        let at = numbers.iter().position(|stream| *stream == number)?;
        let track = i64::try_from(at + 1).ok()?;
        Some(Numbered::Track(TrackId(track)))
    };
    match kind {
        TrackKind::Audio if agreed.audio_is_the_servers() => {
            let mut offered = agreed.audio_choices.iter();
            let at = offered.position(|choice| choice.stream == number);
            at.map(Numbered::Audio)
        }
        TrackKind::Audio => track(&agreed.audio),
        TrackKind::Subtitle => track(&agreed.subtitles).or_else(|| {
            let mut offered = agreed.drawn_choices.iter();
            let at = offered.position(|choice| choice.stream == number);
            at.map(Numbered::Drawn)
        }),
        TrackKind::Video => None,
    }
}

/// The audio what plays can be had with from the server, the one in it on: `wanted` if one
/// was asked for since. Nothing for a file played as it is, whose audio the player chooses
/// among, unless the player picks no tracks.
fn audio_offered(agreed: &Agreed, wanted: Option<i32>) -> Vec<Quality> {
    if !agreed.audio_is_the_servers() {
        return Vec::new();
    }
    let on = wanted.or(agreed.audio.first().copied());
    let offered = agreed.audio_choices.iter().map(|choice| {
        let (name, detail) = app::tracks::told(&choice.name, choice.language.as_deref());
        Quality {
            name,
            detail,
            on: Some(choice.stream) == on,
        }
    });
    offered.collect()
}

/// The subtitles a conversion can have drawn into its picture, the ones in it on: `wanted`
/// if others, or none, were asked for since.
fn drawn_offered(agreed: &Agreed, wanted: Option<i32>) -> Vec<Drawn> {
    let on = wanted.or(agreed.drawn);
    let offered = agreed.drawn_choices.iter().map(|choice| {
        // What tells them from the ones a player draws: the server draws these into the
        // picture it sends.
        let (name, rest) = app::tracks::told(&choice.name, choice.language.as_deref());
        let rest = rest.into_iter().chain(["In the picture".to_owned()]);
        Drawn {
            name,
            detail: Some(rest.collect::<Vec<_>>().join(" · ")),
            language: choice.language.clone(),
            on: Some(choice.stream) == on,
        }
    });
    offered.collect()
}

/// The server's numbers for the audio and the subtitles a report says are on. A player
/// counts the tracks of a kind from 1; no subtitles are -1 to the server, and those in the
/// picture are no track of the player's. Nothing is said before the player has said what
/// plays.
// ponytail: a subtitle file that could not be added makes the ones after it one track
// earlier than this takes them for. Tell them by what they are called if that ever shows.
fn streams_told(agreed: &Agreed, report: &Report) -> (Option<i32>, Option<i32>) {
    let audio = report
        .audio
        .and_then(|track| stream_of(&agreed.audio, track));
    let subtitles = match report.subtitles {
        Some(track) => stream_of(&agreed.subtitles, track),
        None => report.audio.map(|_| agreed.drawn.unwrap_or(-1)),
    };
    (audio, subtitles)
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

/// What the server said about how to play things, to tell it how each goes.
#[derive(Default)]
struct Negotiated {
    by_item: HashMap<ItemId, Agreed>,
    /// How many times each item was asked about. Only the answer to the last asking is what
    /// plays: after a change of quality an earlier one may still be on its way.
    asked: HashMap<ItemId, u64>,
    /// How the item asked about last is delivered.
    latest: Option<PlayMethod>,
}

/// The items a [`Playing`] knows, for whoever adds to what plays while it plays.
pub(crate) type Listed = Rc<RefCell<Vec<MediaItem>>>;

/// Items of a server as what the player plays, one after the other: each from where the user
/// left off in it, with the server told how it goes.
pub(crate) struct Playing {
    connection: Connection,
    /// What is played, and whatever was added since: what the server said of each.
    items: Listed,
    /// Which of them to start with.
    start: usize,
    /// Shared with the futures handed to the player, which run on the UI thread like
    /// everything else here.
    negotiated: Rc<RefCell<Negotiated>>,
    /// The streams somebody picked for an item: what it is asked for with from then on, so
    /// that a conversion of it has that audio in it, and those subtitles on or in its
    /// picture.
    wanted: HashMap<ItemId, Wanted>,
}

impl Playing {
    pub(crate) fn new(connection: Connection, items: Vec<MediaItem>, start: usize) -> Self {
        Self {
            connection,
            items: Rc::new(RefCell::new(items)),
            start,
            negotiated: Rc::default(),
            wanted: HashMap::new(),
        }
    }

    /// Notes the stream of a kind, by the server's number for it, that `item` is to be asked
    /// for with from now on.
    fn want(&mut self, item: &ItemId, kind: TrackKind, stream: i32) {
        let negotiated = self.negotiated.borrow();
        let Some(agreed) = negotiated.by_item.get(item) else {
            return;
        };
        let wanted = self.wanted.entry(item.clone()).or_default();
        wanted.source.clone_from(&agreed.playing.media_source_id);
        match kind {
            TrackKind::Audio => wanted.audio = Some(stream),
            TrackKind::Subtitle => wanted.subtitles = Some(stream),
            TrackKind::Video => {}
        }
    }

    /// The items it knows: add to them what is added to the player's queue, so that it
    /// starts where the user left off in it and counts for its series.
    pub(crate) fn listed(&self) -> Listed {
        self.items.clone()
    }

    /// Keeps a pick for the series `item` is of: the language of the audio, or of the
    /// subtitles, or (`None`) that there are to be no subtitles.
    fn keep_for_series(&self, item: &ItemId, kind: TrackKind, language: Option<Option<String>>) {
        let Some((user, series)) = self.series_of(item) else {
            return;
        };
        let kept = {
            let kept = self.connection.series_tracks.lock();
            let mut kept = kept.unwrap_or_else(PoisonError::into_inner);
            let mut choice = tracks::read(&kept, &user, &series);
            match (kind, language) {
                (TrackKind::Audio, Some(Some(language))) => choice.audio = Some(language),
                (TrackKind::Subtitle, None) => choice.subtitles = Some(None),
                (TrackKind::Subtitle, Some(Some(language))) => {
                    choice.subtitles = Some(Some(language));
                }
                // A track that says no language: nothing to know it by in the next episode.
                _ => return,
            }
            *kept = tracks::write(&kept, &user, &series, &choice);
            kept.clone()
        };
        self.connection.keep(SERIES_TRACKS, kept);
    }

    /// Whose choice of tracks holds for `item`, and for what: the user's id and that of the
    /// series it is an episode of. `None` for what is of no series.
    fn series_of(&self, item: &ItemId) -> Option<(String, String)> {
        let items = self.items.borrow();
        let known = items.iter().find(|known| &known.id == item)?;
        let user = self.connection.client.session()?.user_id.clone();
        Some((user, known.series.as_ref()?.0.clone()))
    }
}

impl Source for Playing {
    fn waiting(&self) -> String {
        let items = self.items.borrow();
        let first = items.get(self.start);
        first.map(|item| item.name.clone()).unwrap_or_default()
    }

    fn open(&mut self) -> Pending<Opened> {
        let items = self.items.borrow();
        let items = items
            .iter()
            .map(|item| {
                let title = crate::browse::playing_title(item);
                QueueItem::new(item.id.clone(), MediaKind::Video, title)
            })
            .collect();
        Box::pin(std::future::ready(Ok(Opened {
            items,
            start: self.start,
        })))
    }

    fn locate(&mut self, item: &ItemId, capabilities: &PlayerCapabilities) -> Pending<Located> {
        let negotiating = self.connection.network.run(negotiate(
            self.connection.client.clone(),
            item.clone(),
            capabilities.clone(),
            self.connection.limit(),
            // From where the user left off in this one.
            self.items
                .borrow()
                .iter()
                .find(|known| &known.id == item)
                .map(|known| known.user_data.resume_position)
                .unwrap_or_default(),
            // With what was picked for its series, if it is of one.
            self.series_of(item)
                .map_or_else(tracks::Choice::default, |(user, series)| {
                    let kept = self.connection.series_tracks.lock();
                    tracks::read(
                        &kept.unwrap_or_else(PoisonError::into_inner),
                        &user,
                        &series,
                    )
                }),
            self.wanted.get(item).cloned(),
        ));
        let (negotiated, item) = (self.negotiated.clone(), item.clone());
        let (network, client) = (
            self.connection.network.clone(),
            self.connection.client.clone(),
        );
        let asked = {
            let mut negotiated = negotiated.borrow_mut();
            let asked = negotiated.asked.entry(item.clone()).or_default();
            *asked += 1;
            *asked
        };
        // Its intro and its credits, asked for meanwhile. It plays without them too.
        let segments = network.run({
            let (client, item) = (client.clone(), item.clone());
            async move {
                Ok(client.segments(&item).await.unwrap_or_else(|problem| {
                    log::info!("the server did not say what could be skipped: {problem}");
                    Vec::new()
                }))
            }
        });
        Box::pin(async move {
            let (request, agreed) = negotiating.await?;
            let segments = segments.await.unwrap_or_default();
            let note = match agreed.playing.method {
                PlayMethod::DirectPlay => "the file as it is",
                PlayMethod::Transcode => "converted by the server",
            };
            let previews = agreed.thumbnails.map(|thumbnails| {
                let (item, source) = (item.clone(), agreed.playing.media_source_id.clone());
                // ponytail: every sheet comes from the server each time it is wanted. The
                // cache on disk that posters have would spare that for what is seen again.
                let sheet = move |sheet| -> Pending<Vec<u8>> {
                    let (client, item, source) = (client.clone(), item.clone(), source.clone());
                    Box::pin(network.run(async move {
                        let width = thumbnails.width;
                        let fetched = client.thumbnail_sheet(&item, &source, width, sheet).await;
                        fetched.map_err(|error| error.to_string())
                    }))
                };
                Previews {
                    thumbnails,
                    sheet: Rc::new(sheet),
                }
            });
            let mut negotiated = negotiated.borrow_mut();
            if negotiated.asked.get(&item) == Some(&asked) {
                negotiated.latest = Some(agreed.playing.method);
                negotiated.by_item.insert(item, agreed);
            }
            Ok(Located {
                request,
                note: Some(note.to_owned()),
                previews,
                segments,
            })
        })
    }

    fn report(&mut self, item: &ItemId, report: Report) {
        let Some(agreed) = self.negotiated.borrow().by_item.get(item).cloned() else {
            return;
        };
        let (audio_stream, subtitle_stream) = streams_told(&agreed, &report);
        let playing = NowPlaying {
            position: report.position,
            paused: report.paused,
            audio_stream,
            subtitle_stream,
            ..agreed.playing
        };
        self.connection
            .network
            .send(tell(self.connection.client.clone(), report.kind, playing));
    }

    fn picked(&mut self, item: &ItemId, kind: TrackKind, track: Option<&Track>) {
        // A conversion of it later, as after a change of quality, is asked for with the
        // same: and one that has subtitles in its picture, without them.
        let stream = {
            let negotiated = self.negotiated.borrow();
            let agreed = negotiated.by_item.get(item);
            agreed.and_then(|agreed| match (kind, track) {
                (TrackKind::Audio, Some(track)) => stream_of(&agreed.audio, track.id),
                (TrackKind::Subtitle, Some(track)) => stream_of(&agreed.subtitles, track.id),
                (TrackKind::Subtitle, None) => Some(-1),
                _ => None,
            })
        };
        if let Some(stream) = stream {
            self.want(item, kind, stream);
        }
        let language = track.map(|track| track.language.as_deref().and_then(tracks::word));
        self.keep_for_series(item, kind, language);
    }

    fn numbered(&self, item: &ItemId, kind: TrackKind, number: i32) -> Option<Numbered> {
        let negotiated = self.negotiated.borrow();
        numbered(negotiated.by_item.get(item)?, kind, number)
    }

    fn audio(&self, item: &ItemId) -> Vec<Quality> {
        let negotiated = self.negotiated.borrow();
        let wanted = self.wanted.get(item).and_then(|wanted| wanted.audio);
        let agreed = negotiated.by_item.get(item);
        agreed.map_or_else(Vec::new, |agreed| audio_offered(agreed, wanted))
    }

    fn set_audio(&mut self, item: &ItemId, index: usize) {
        let picked = {
            let negotiated = self.negotiated.borrow();
            let agreed = negotiated.by_item.get(item);
            agreed.and_then(|agreed| agreed.audio_choices.get(index).cloned())
        };
        let Some(picked) = picked else {
            return;
        };
        // For its series too, as a track picked in the player is.
        let language = picked.language.as_deref().and_then(tracks::word);
        self.want(item, TrackKind::Audio, picked.stream);
        self.keep_for_series(item, TrackKind::Audio, Some(language));
    }

    fn drawn(&self, item: &ItemId) -> Vec<Drawn> {
        let negotiated = self.negotiated.borrow();
        let wanted = self.wanted.get(item).and_then(|wanted| wanted.subtitles);
        let agreed = negotiated.by_item.get(item);
        agreed.map_or_else(Vec::new, |agreed| drawn_offered(agreed, wanted))
    }

    fn set_drawn(&mut self, item: &ItemId, index: usize) {
        let picked = {
            let negotiated = self.negotiated.borrow();
            let agreed = negotiated.by_item.get(item);
            agreed.and_then(|agreed| agreed.drawn_choices.get(index).cloned())
        };
        let Some(picked) = picked else {
            return;
        };
        let language = picked.language.as_deref().and_then(tracks::word);
        self.want(item, TrackKind::Subtitle, picked.stream);
        self.keep_for_series(item, TrackKind::Subtitle, Some(language));
    }

    // `finish` stays the default, which does nothing: leaving the player must not wait for the
    // server. What is still on its way is waited for when the program ends
    // ([`Connection::finish`]).

    fn qualities(&self) -> Vec<Quality> {
        let in_use = self.connection.max_bitrate();
        qualities(in_use)
            .into_iter()
            .map(|limit| Quality {
                name: quality_name(limit),
                detail: None,
                on: limit == in_use,
            })
            .collect()
    }

    fn set_quality(&mut self, index: usize) {
        self.connection.set_quality(index);
    }

    fn skips_unasked(&self) -> bool {
        self.connection.skips()
    }

    fn passthrough(&self) -> bool {
        self.connection.passthrough()
    }

    fn set_passthrough(&mut self, on: bool) {
        self.connection.set_passthrough(on);
    }

    fn goes_on(&self) -> bool {
        self.connection.goes_on()
    }

    fn step(&self) -> Option<Duration> {
        Some(Duration::from_secs(self.connection.step().into()))
    }

    fn summary(&self) -> String {
        let method = self.negotiated.borrow().latest;
        format!(
            "method={method:?} quality={:?} device={:?} entry={:?}",
            quality_name(self.connection.max_bitrate()),
            self.connection.device_id,
            self.connection.entry
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file played as it is, with audio and subtitles inside in these languages and
    /// subtitle files in those; the server would have the first of each on.
    fn file(audio: &[&str], inside: &[&str], files: &[&str]) -> (PlaybackSource, LoadRequest) {
        let languages = |said: &[&str]| -> Vec<Option<String>> {
            said.iter().map(|said| Some((*said).to_owned())).collect()
        };
        let subtitles = files.iter().enumerate().map(|(index, said)| {
            let on = inside.is_empty() && index == 0;
            jellyfin::SubtitleFile {
                url: format!("http://h/{index}"),
                language: Some((*said).to_owned()),
                title: None,
                on,
                stream: 0,
            }
        });
        let source = PlaybackSource {
            url: "http://h/v".to_owned(),
            headers: Vec::new(),
            method: PlayMethod::DirectPlay,
            hls: false,
            media_source_id: "source".to_owned(),
            play_session_id: None,
            subtitles: subtitles.collect(),
            audio_track: Some(1),
            subtitle_track: (!inside.is_empty()).then_some(1),
            audio_streams: Vec::new(),
            subtitle_streams: Vec::new(),
            audio_languages: languages(audio),
            subtitle_languages: languages(&[inside, files].concat()),
            audio_choices: Vec::new(),
            drawn_choices: Vec::new(),
            drawn: None,
        };
        let mut request = LoadRequest::new("http://h/v".parse().unwrap(), MediaKind::Video);
        request.audio_track = Some(TrackId(1));
        request.subtitle_track = match source.subtitle_track {
            Some(_) => SubtitleStart::Track(TrackId(1)),
            None => SubtitleStart::Off,
        };
        (source, request)
    }

    #[test]
    fn what_was_picked_for_a_series_is_what_its_next_episode_starts_with() {
        let wanted = |audio: Option<&str>, subtitles: Option<Option<&str>>| tracks::Choice {
            audio: audio.map(str::to_owned),
            subtitles: subtitles.map(|said| said.map(str::to_owned)),
        };
        let started = |wanted: tracks::Choice, inside: &[&str], files: &[&str]| {
            let (mut source, mut request) = file(&["eng", "POR"], inside, files);
            start_with(&wanted, &mut source, &mut request);
            let on: Vec<bool> = source.subtitles.iter().map(|file| file.on).collect();
            (request.audio_track, request.subtitle_track, on)
        };
        let track = |number| SubtitleStart::Track(TrackId(number));
        let both = ["eng", "por"];

        // Nothing picked: the server's pick stands.
        let nothing = wanted(None, None);
        assert_eq!(
            started(nothing, &both, &[]),
            (Some(TrackId(1)), track(1), vec![])
        );
        // The audio in the language picked, however the file writes it; the subtitles
        // inside it in theirs.
        let portuguese = wanted(Some("por"), Some(Some("por")));
        assert_eq!(
            started(portuguese.clone(), &both, &[]),
            (Some(TrackId(2)), track(2), vec![])
        );
        // Subtitles that are a file of their own: no track inside, and that file on.
        assert_eq!(
            started(portuguese.clone(), &[], &both),
            (Some(TrackId(2)), SubtitleStart::Off, vec![false, true])
        );
        // Inside and beside: the first that is in the language, which is inside.
        assert_eq!(
            started(portuguese, &["eng"], &["por"]),
            (Some(TrackId(2)), SubtitleStart::Off, vec![true])
        );
        // None picked: none, whatever the server would have on.
        let none = wanted(None, Some(None));
        assert_eq!(
            started(none.clone(), &both, &[]),
            (Some(TrackId(1)), SubtitleStart::Off, vec![])
        );
        assert_eq!(
            started(none, &[], &both),
            (Some(TrackId(1)), SubtitleStart::Off, vec![false, false])
        );
        // A language this episode does not have: as the server picks.
        let german = wanted(Some("deu"), Some(Some("deu")));
        assert_eq!(
            started(german.clone(), &both, &[]),
            (Some(TrackId(1)), track(1), vec![])
        );
        assert_eq!(
            started(german, &[], &both),
            (Some(TrackId(1)), SubtitleStart::Off, vec![true, false])
        );
    }

    #[test]
    fn a_conversion_is_asked_for_with_the_audio_somebody_picked() {
        let choice = |stream, language: &str| StreamChoice {
            stream,
            name: format!("Audio in {language}"),
            language: Some(language.to_owned()),
        };
        // English, English again (people talking over it), Portuguese; English is in it.
        let (mut source, _) = file(&["eng"], &[], &[]);
        source.method = PlayMethod::Transcode;
        source.audio_streams = vec![1];
        source.audio_choices = vec![choice(1, "eng"), choice(2, "ENG"), choice(3, "por")];
        let wanted = |language: Option<&str>| tracks::Choice {
            audio: language.map(str::to_owned),
            subtitles: None,
        };
        // Nothing picked for the series, or what is in it already: asked once.
        let other =
            |language, source: &PlaybackSource| other_audio(&wanted(language), source, false);
        assert_eq!(other(None, &source), None);
        assert_eq!(other(Some("eng"), &source), None);
        // Another language: asked again, with the server's number for it.
        assert_eq!(other(Some("por"), &source), Some(3));
        // A language it does not have: as the server picks.
        assert_eq!(other(Some("deu"), &source), None);
        // The second English one is in it: it is in the language, and stays.
        source.audio_streams = vec![2];
        assert_eq!(other(Some("eng"), &source), None);
        // A file played as it is has them all inside, and is asked about once.
        source.method = PlayMethod::DirectPlay;
        assert_eq!(other(Some("por"), &source), None);
        // Unless its player picks no tracks: the first is all that one plays of it, and
        // another is asked for as of a conversion.
        assert_eq!(other_audio(&wanted(Some("por")), &source, true), Some(3));
        assert_eq!(other_audio(&wanted(Some("eng")), &source, true), None);
        assert_eq!(other_audio(&wanted(None), &source, true), None);

        // What the window is offered: all of them for a conversion, the one in it on, or
        // the one asked for since; none for a file played as it is.
        let agreed = |method| Agreed {
            playing: NowPlaying {
                item: ItemId::from("item"),
                media_source_id: "source".to_owned(),
                play_session_id: None,
                method,
                position: Duration::ZERO,
                paused: false,
                audio_stream: None,
                subtitle_stream: None,
            },
            audio: vec![2],
            subtitles: Vec::new(),
            audio_choices: source.audio_choices.clone(),
            drawn_choices: Vec::new(),
            drawn: None,
            picks_no_tracks: false,
            thumbnails: None,
        };
        let on = |agreed: &Agreed, wanted| -> Vec<bool> {
            let offered = audio_offered(agreed, wanted);
            offered.iter().map(|audio| audio.on).collect()
        };
        let converted = agreed(PlayMethod::Transcode);
        // By the server's number, the audio of a conversion is one of those to ask for.
        let audio = |number| numbered(&converted, TrackKind::Audio, number);
        assert_eq!(audio(3), Some(Numbered::Audio(2)));
        assert_eq!(audio(7), None);
        assert_eq!(on(&converted, None), [false, true, false]);
        assert_eq!(on(&converted, Some(3)), [false, false, true]);
        // Named by its language, with the server's words for the rest beside it.
        let third = &audio_offered(&converted, None)[2];
        assert_eq!(
            (third.name.as_str(), third.detail.as_deref()),
            ("Portuguese", Some("Audio in por"))
        );
        assert!(audio_offered(&agreed(PlayMethod::DirectPlay), Some(3)).is_empty());
        // A player that picks no tracks plays the first audio of a file as it is, and is
        // offered the others as of a conversion.
        let mut whole = agreed(PlayMethod::DirectPlay);
        (whole.picks_no_tracks, whole.audio) = (true, vec![1]);
        assert_eq!(on(&whole, None), [true, false, false]);
        assert_eq!(on(&whole, Some(3)), [false, false, true]);
        let audio = numbered(&whole, TrackKind::Audio, 3);
        assert_eq!(audio, Some(Numbered::Audio(2)));
    }

    #[test]
    fn a_conversion_is_asked_for_with_the_subtitles_only_it_can_draw() {
        let pictures = |stream, language: &str| StreamChoice {
            stream,
            name: format!("Pictures in {language}"),
            language: Some(language.to_owned()),
        };
        // English as a file beside it; French and German only as pictures.
        let (mut source, _) = file(&["eng"], &[], &["eng"]);
        source.method = PlayMethod::Transcode;
        source.drawn_choices = vec![pictures(5, "fra"), pictures(6, "deu")];
        let other = |subtitles: Option<Option<&str>>, source: &PlaybackSource| {
            let wanted = tracks::Choice {
                audio: None,
                subtitles: subtitles.map(|said| said.map(str::to_owned)),
            };
            other_drawn(&wanted, source)
        };
        // Nothing picked for the series, none, or a language the player gets: asked once.
        assert_eq!(other(None, &source), None);
        assert_eq!(other(Some(None), &source), None);
        assert_eq!(other(Some(Some("eng")), &source), None);
        // A language there is only in pictures: asked again, for those in the picture.
        assert_eq!(other(Some(Some("deu")), &source), Some(6));
        // A language it does not have: as the server picks.
        assert_eq!(other(Some(Some("por")), &source), None);
        // The server drew the French ones in by itself: right for French, and asked again
        // without for none and for a language that comes as a file.
        source.drawn = Some(5);
        assert_eq!(other(None, &source), None);
        assert_eq!(other(Some(Some("fra")), &source), None);
        assert_eq!(other(Some(Some("deu")), &source), Some(6));
        assert_eq!(other(Some(None), &source), Some(-1));
        assert_eq!(other(Some(Some("eng")), &source), Some(-1));

        let agreed = Agreed {
            playing: NowPlaying {
                item: ItemId::from("item"),
                media_source_id: "source".to_owned(),
                play_session_id: None,
                method: PlayMethod::Transcode,
                position: Duration::ZERO,
                paused: false,
                audio_stream: None,
                subtitle_stream: None,
            },
            audio: vec![1],
            subtitles: vec![3],
            audio_choices: Vec::new(),
            drawn_choices: source.drawn_choices.clone(),
            drawn: Some(5),
            picks_no_tracks: false,
            thumbnails: None,
        };
        // What the window is offered: the ones in the picture on, or what was asked for
        // since, which may be a file or none.
        let on = |wanted| -> Vec<bool> {
            let offered = drawn_offered(&agreed, wanted);
            offered.iter().map(|drawn| drawn.on).collect()
        };
        assert_eq!(on(None), [true, false]);
        assert_eq!(on(Some(6)), [false, true]);
        assert_eq!(on(Some(3)), [false, false]);
        assert_eq!(on(Some(-1)), [false, false]);
        let first = &drawn_offered(&agreed, None)[0];
        assert_eq!(first.name, "French");
        assert_eq!(
            first.detail.as_deref(),
            Some("Pictures in fra · In the picture")
        );
        assert_eq!(first.language.as_deref(), Some("fra"));
        // By the server's number: the file is a track of the player's, the pictures are
        // the server's to draw.
        let subtitles = |number| numbered(&agreed, TrackKind::Subtitle, number);
        assert_eq!(subtitles(3), Some(Numbered::Track(TrackId(1))));
        assert_eq!(subtitles(6), Some(Numbered::Drawn(1)));
        assert_eq!(subtitles(9), None);
        // The server is told of the ones in the picture, which the player knows nothing of.
        let report = |subtitles: Option<i64>| Report {
            kind: ReportKind::Progress,
            item: domain::QueueId::fresh(),
            position: Duration::ZERO,
            paused: false,
            audio: Some(TrackId(1)),
            subtitles: subtitles.map(TrackId),
        };
        assert_eq!(streams_told(&agreed, &report(None)), (Some(1), Some(5)));
        assert_eq!(streams_told(&agreed, &report(Some(1))), (Some(1), Some(3)));
    }

    #[test]
    fn the_tracks_that_are_on_are_told_by_the_servers_numbers() {
        let agreed = Agreed {
            playing: NowPlaying {
                item: ItemId::from("item"),
                media_source_id: "source".to_owned(),
                play_session_id: None,
                method: PlayMethod::DirectPlay,
                position: Duration::ZERO,
                paused: false,
                audio_stream: None,
                subtitle_stream: None,
            },
            // Two subtitle files, numbered first, then what is inside the file.
            audio: vec![3, 4],
            subtitles: vec![5, 0, 1],
            audio_choices: Vec::new(),
            drawn_choices: Vec::new(),
            drawn: None,
            picks_no_tracks: false,
            thumbnails: None,
        };
        // And the other way, for another client that asks by them.
        let track = |track| Some(Numbered::Track(TrackId(track)));
        assert_eq!(numbered(&agreed, TrackKind::Audio, 4), track(2));
        assert_eq!(numbered(&agreed, TrackKind::Subtitle, 5), track(1));
        assert_eq!(numbered(&agreed, TrackKind::Subtitle, 1), track(3));
        assert_eq!(numbered(&agreed, TrackKind::Subtitle, 4), None);
        assert_eq!(numbered(&agreed, TrackKind::Video, 0), None);
        let told = |audio: Option<i64>, subtitles: Option<i64>| {
            let report = Report {
                kind: ReportKind::Progress,
                item: domain::QueueId::fresh(),
                position: Duration::ZERO,
                paused: false,
                audio: audio.map(TrackId),
                subtitles: subtitles.map(TrackId),
            };
            streams_told(&agreed, &report)
        };
        assert_eq!(told(Some(2), Some(3)), (Some(4), Some(1)));
        // No subtitles is something to say; a track nobody agreed on is not.
        assert_eq!(told(Some(1), None), (Some(3), Some(-1)));
        assert_eq!(told(Some(9), Some(0)), (None, None));
        // Nothing before the player has said what plays.
        assert_eq!(told(None, None), (None, None));
    }

    #[test]
    fn the_limit_kept_is_read_back_and_anything_else_is_none() {
        assert_eq!(kept_limit(Some("8000000\n".to_owned())), 8_000_000);
        assert_eq!(kept_limit(Some("0".to_owned())), 0);
        assert_eq!(kept_limit(Some("fast".to_owned())), 0);
        assert_eq!(kept_limit(None), 0);
    }

    /// Against the disposable server from `spikes/fixtures`: what it answers is kept, is
    /// there for the next run, and is gone once the user signs out (docs/decisions/0072).
    /// Says how long the server took to answer and how long what was kept did.
    ///
    /// Skipped unless the run names the server and a user of it, and has settings and a
    /// cache of its own, in two new folders:
    ///
    ///   BLITFIN_TEST_SERVER=http://127.0.0.1:8096 BLITFIN_TEST_USER=<name> \
    ///   BLITFIN_TEST_PASSWORD=<password> BLITFIN_SECRETS=file BLITFIN_CONFIG_DIR=<folder> \
    ///   BLITFIN_CACHE_DIR=<folder> cargo test -p blitfin answers_are_kept -- --nocapture
    #[test]
    fn answers_are_kept_for_the_next_run_and_forgotten_at_signing_out() {
        let said = |name: &str| std::env::var(name).ok();
        let needed = [
            "BLITFIN_TEST_SERVER",
            "BLITFIN_TEST_USER",
            "BLITFIN_TEST_PASSWORD",
            "BLITFIN_CONFIG_DIR",
            "BLITFIN_CACHE_DIR",
        ];
        let own = said("BLITFIN_SECRETS").as_deref() == Some("file");
        let [Some(server), Some(user), Some(password), Some(_), Some(_)] = needed.map(said) else {
            return eprintln!("skipped: not all of {needed:?} are set");
        };
        if !own {
            return eprintln!("skipped: BLITFIN_SECRETS is not \"file\"");
        }
        let open = |password: Option<String>| {
            let args = ServerArgs {
                who: Some((server.clone(), user.clone())),
                password,
                ..ServerArgs::default()
            };
            async move {
                let opened = Connection::open(&args).await;
                opened.unwrap_or_else(|refused| panic!("not let in: {:?}", refused.problem))
            }
        };
        futures::executor::block_on(async {
            let first = open(Some(password)).await;
            let asked = web_time::Instant::now();
            let home = first.home().await.unwrap();
            let server_took = asked.elapsed();
            let asked = web_time::Instant::now();
            assert_eq!(first.kept(Asked::home()).await, Some(home.clone()));
            eprintln!(
                "home: the server {server_took:?}, kept {:?}",
                asked.elapsed()
            );

            let a_series = ItemQuery {
                recursive: true,
                kinds: vec![ItemKind::Series],
                limit: Some(1),
                ..ItemQuery::default()
            };
            let series = first.items(a_series).await.unwrap().items.remove(0).id;
            assert!(!first.asked_lately(&Asked::about(&series)));
            let asked = web_time::Instant::now();
            let about = first.about(series.clone()).await.unwrap();
            let server_took = asked.elapsed();
            assert!(!about.inside.is_empty(), "a series has seasons");
            assert!(first.asked_lately(&Asked::about(&series)));

            // The next run: by the sign-in the first one kept, and from the disk.
            let second = open(None).await;
            assert!(!second.asked_lately(&Asked::about(&series)));
            let asked = web_time::Instant::now();
            assert_eq!(second.kept(Asked::about(&series)).await, Some(about));
            let from_disk = asked.elapsed();
            eprintln!("a series' page: the server {server_took:?}, the disk {from_disk:?}");
            assert_eq!(second.kept(Asked::home()).await, Some(home));

            // Cleared from the settings (docs/decisions/0073): the answers go, and the
            // pictures, and whoever is signed in stays so.
            let pictures = crate::paths::cache_dir().unwrap().join("pictures");
            std::fs::create_dir_all(&pictures).unwrap();
            std::fs::write(pictures.join("a-picture"), b"kept").unwrap();
            second.clear_kept().await;
            assert_eq!(second.kept(Asked::home()).await, None);
            assert_eq!(std::fs::read_dir(&pictures).unwrap().count(), 0);
            let home = second.home().await.unwrap();
            assert_eq!(second.kept(Asked::home()).await, Some(home));

            // Signed out, nothing of it stays, in memory or for a run after.
            let user = second
                .client
                .session()
                .map(|session| session.user_id.clone());
            second.sign_out().await;
            assert_eq!(second.kept(Asked::home()).await, None);
            let later = Answers::new(&second.server_id, &user.unwrap());
            assert_eq!(later.kept(&Asked::home()).await, None);
            assert_eq!(later.kept(&Asked::about(&series)).await, None);
        });
    }

    #[test]
    fn the_qualities_on_offer_include_a_limit_of_ones_own() {
        let names =
            |in_use| -> Vec<String> { qualities(in_use).into_iter().map(quality_name).collect() };
        // By the size of picture each is known by, the biggest first.
        let ladder = ["Original", "4K", "1080p", "720p", "480p"];
        assert_eq!(names(None), ladder);
        assert_eq!(names(Some(8_000_000)), ladder);
        // One from the command line that is of no size gets a row where it belongs, by
        // the bits it is.
        assert_eq!(
            names(Some(2_500_000)),
            ["Original", "4K", "1080p", "720p", "480p", "Up to 2.5 Mbps"]
        );
        assert_eq!(
            names(Some(20_000_000)),
            ["Original", "4K", "1080p", "Up to 20 Mbps", "720p", "480p"]
        );
    }

    #[test]
    fn a_limit_known_by_a_size_is_on_how_wide_the_picture_is() {
        assert_eq!(
            quality_width(None),
            None,
            "the original is as wide as it is"
        );
        assert_eq!(quality_width(Some(120_000_000)), Some(3840));
        assert_eq!(quality_width(Some(40_000_000)), Some(1920));
        assert_eq!(quality_width(Some(8_000_000)), Some(1280));
        assert_eq!(quality_width(Some(3_000_000)), Some(854));
        // One of no size is on the bits alone: the server makes of the picture what fits.
        assert_eq!(quality_width(Some(100_000)), None);
        // Wider goes with more bits, all the way down.
        let sizes = QUALITIES.iter().skip(1);
        let pairs: Vec<(u32, u32)> = sizes.map(|(_, w, b)| (w.unwrap(), b.unwrap())).collect();
        assert!(
            pairs
                .windows(2)
                .all(|two| two[0].0 > two[1].0 && two[0].1 > two[1].1)
        );
    }
}
