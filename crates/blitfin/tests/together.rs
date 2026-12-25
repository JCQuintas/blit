//! Two members of a group, each with mpv itself for a player, and a real server between
//! them (docs/decisions/0071). What `crates/player/tests/group.rs` tries against a pretend
//! player and `web/together.mjs` in two browsers is tried here with the player the programs
//! have: with neither sound nor picture, so no window opens.
//!
//! Skipped unless `BLITFIN_TEST_SERVER` names the disposable server from `spikes/fixtures`:
//!
//!   BLITFIN_TEST_SERVER=http://127.0.0.1:8096 cargo test -p blitfin --test together
//!
//! Its two users are `BLITFIN_TEST_USER` with `BLITFIN_TEST_PASSWORD` and `BLITFIN_TEST_GUEST`
//! with `BLITFIN_TEST_GUEST_PASSWORD`, or the two that `spikes/fixtures/jellyfin_setup.py`
//! makes. It runs in real time, about a minute, and leaves the long film marked as played
//! that far (`spikes/fixtures/reset_marks.py`).
//!
//! What stands between the server and a session here is this file's own: a test from
//! outside the program cannot reach `root.rs` and `server.rs`, which the browsers try.

#![cfg(not(target_arch = "wasm32"))]
// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{ItemKind, MediaKind, PlayerCapabilities, QueueItem};
use futures::{SinkExt as _, StreamExt as _};
use jellyfin::{
    ClientIdentity, GroupMessage, GroupOrder, GroupRepeat, GroupReport, ItemQuery, Jellyfin,
    ServerClock, SocketProtocol, SortBy,
};
use player::{
    CommandSource, GroupAct, GroupAsk, GroupAuthority, GroupPlace, LoadRequest, PlaybackCommand,
    PlaybackSession, Player as _, PlayerEvent, RepeatMode, SessionEvent, Status,
};
use player_mpv::MpvPlayer;
use std::{
    sync::mpsc::{Receiver, channel},
    time::{Duration, Instant},
};
use tokio_tungstenite::tungstenite::Message;

/// Somebody signed in, in a group or about to be, with a player of their own.
struct Member {
    client: Jellyfin,
    socket: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    protocol: SocketProtocol,
    clock: ServerClock,
    session: PlaybackSession,
    capabilities: PlayerCapabilities,
    events: Receiver<PlayerEvent>,
    asks: Receiver<GroupAsk>,
    /// Where the group said that what it plays starts.
    from: Duration,
    /// What the group was asked for, by the name of the call, since this was last read.
    asked: Vec<&'static str>,
}

impl Member {
    async fn new(server: &str, device_id: &str, name: &str, password: &str) -> Self {
        use tokio_tungstenite::tungstenite::{
            client::IntoClientRequest as _,
            http::{HeaderName, HeaderValue},
        };
        let identity = ClientIdentity {
            client: "Blitfin".into(),
            device: "live test".into(),
            device_id: device_id.into(),
            version: "0.1.0".into(),
        };
        let mut client = Jellyfin::new(server, identity).unwrap();
        client.sign_in(name, password).await.unwrap();
        let request = client.socket_request().unwrap();
        let mut handshake = request.url.as_str().into_client_request().unwrap();
        for (name, value) in &request.headers {
            let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
            handshake
                .headers_mut()
                .insert(name, HeaderValue::from_str(value).unwrap());
        }
        let (socket, _) = tokio_tungstenite::connect_async(handshake).await.unwrap();
        let mut protocol = SocketProtocol::new();
        protocol.opened();
        // The server's time, the best of a few askings, and how long a word takes.
        let mut clock = ServerClock::new();
        for _ in 0..3 {
            clock.record(client.clock_sample().await.unwrap());
        }
        client
            .group_ping(clock.round_trip().unwrap() / 2)
            .await
            .unwrap();

        let (says, events) = channel();
        let player = MpvPlayer::without_output(move |event| {
            let _ = says.send(event);
        })
        .unwrap();
        let capabilities = player.capabilities();
        let (asking, asks) = channel();
        let authority = GroupAuthority::new(move |ask| {
            let _ = asking.send(ask);
        });
        Self {
            client,
            socket,
            protocol,
            clock,
            session: PlaybackSession::new(Box::new(player), Box::new(authority)),
            capabilities,
            events,
            asks,
            from: Duration::ZERO,
            asked: Vec::new(),
        }
    }

    /// Does once what the program does all the time: hears the player, does what is due,
    /// finds what is to be played, passes on what the group is asked, and hears the server.
    async fn step(&mut self) {
        while let Ok(event) = self.events.try_recv() {
            self.session.handle_player_event(event, Instant::now());
        }
        self.session.poll(Instant::now());
        for event in self.session.take_events() {
            let SessionEvent::SourceNeeded {
                queue_id, item_id, ..
            } = event
            else {
                continue;
            };
            let source = self
                .client
                .playback_source(&item_id, MediaKind::Video, &self.capabilities, None)
                .await
                .unwrap();
            let mut request = LoadRequest::new(source.url.parse().unwrap(), MediaKind::Video);
            (request.start, request.headers) = (self.from, source.headers);
            self.session.provide_source(queue_id, request);
        }
        while let Ok(ask) = self.asks.try_recv() {
            self.ask(ask).await;
        }
        // One thing the server said, if it said one within a moment.
        let waited = tokio::time::timeout(Duration::from_millis(4), self.socket.next());
        let Ok(Some(Ok(Message::Text(text)))) = waited.await else {
            return;
        };
        let received = self.protocol.received(text.as_str(), Instant::now());
        for reply in received.replies {
            self.socket.send(Message::text(reply)).await.unwrap();
        }
        let Some(said) = received.message.as_ref().and_then(GroupMessage::read) else {
            return;
        };
        match said {
            // As `PlayerView::play_as_told` and `root.rs` do it between them.
            GroupMessage::Queue(queue) => {
                let Some(start) = queue.playing else {
                    return;
                };
                let entry = queue.entries[start].0;
                let state = self.session.state();
                let plays = state.current == Some(entry) && state.status != Status::Idle;
                let had: Vec<_> = self.session.queue().items().iter().collect();
                let same = had.iter().map(|item| item.queue_id).collect::<Vec<_>>()
                    == queue
                        .entries
                        .iter()
                        .map(|(entry, _)| *entry)
                        .collect::<Vec<_>>();
                let entries = queue.entries.into_iter();
                let items = entries.map(|(queue_id, item_id)| QueueItem {
                    queue_id,
                    item_id,
                    kind: MediaKind::Video,
                    title: String::new(),
                });
                let items: Vec<QueueItem> = items.collect();
                if plays && !queue.anew {
                    if !same {
                        self.told(PlaybackCommand::Requeue { items });
                    }
                } else {
                    self.from = queue.position;
                    self.told(if same {
                        PlaybackCommand::PlayItem(entry)
                    } else {
                        PlaybackCommand::SetQueue { items, start }
                    });
                }
                self.told(PlaybackCommand::SetRepeat(match queue.repeat {
                    GroupRepeat::Off => RepeatMode::Off,
                    GroupRepeat::All => RepeatMode::All,
                    GroupRepeat::One => RepeatMode::One,
                }));
            }
            GroupMessage::Command(command) => {
                let act = match command.order {
                    GroupOrder::Play => GroupAct::Play,
                    GroupOrder::Pause => GroupAct::Pause,
                    GroupOrder::Seek => GroupAct::Seek,
                    GroupOrder::Stop => GroupAct::Stop,
                };
                self.told(PlaybackCommand::Group {
                    act,
                    entry: command.entry,
                    position: command.position,
                    at: self.clock.to_local(command.at).unwrap(),
                });
            }
            _ => {}
        }
    }

    /// What the group says, to the session.
    fn told(&mut self, command: PlaybackCommand) {
        self.session
            .dispatch(command, CommandSource::SyncPlay, Instant::now());
    }

    /// What somebody at this member's keys does.
    fn press(&mut self, command: PlaybackCommand) {
        self.session
            .dispatch(command, CommandSource::LocalUi, Instant::now());
    }

    /// What the authority asks of the group, to the server.
    async fn ask(&mut self, ask: GroupAsk) {
        let report = |place: GroupPlace| GroupReport {
            at: self.clock.to_server(place.at).unwrap(),
            position: place.position,
            playing: place.playing,
            entry: place.entry,
        };
        let (name, sent) = match ask {
            GroupAsk::Play => ("play", self.client.group_unpause().await),
            GroupAsk::Pause => ("pause", self.client.group_pause().await),
            GroupAsk::Seek(to) => ("seek", self.client.group_seek(to).await),
            GroupAsk::Next(entry) => ("next", self.client.group_next(entry).await),
            GroupAsk::Previous(entry) => ("previous", self.client.group_previous(entry).await),
            GroupAsk::Waiting(place) => {
                let waiting = self.client.group_waiting(report(place)).await;
                ("waiting", waiting)
            }
            GroupAsk::Ready(place) => ("ready", self.client.group_ready(report(place)).await),
            GroupAsk::Queue { .. } => panic!("nothing here picks something to play"),
        };
        sent.unwrap();
        self.asked.push(name);
    }

    /// Where this member's player is at `now`, and whether it plays.
    fn place(&self, now: Instant) -> (f64, bool) {
        let state = self.session.state();
        let plays = state.status == Status::Loaded && !state.paused && !state.buffering;
        let since = state.position_at.filter(|_| plays);
        let gone = since.map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        ((state.position + gone).as_secs_f64(), plays)
    }
}

/// Both go on for `time`.
async fn pass(first: &mut Member, second: &mut Member, time: Duration) {
    let until = Instant::now() + time;
    while Instant::now() < until {
        first.step().await;
        second.step().await;
    }
}

/// Where the two are at one moment, how far apart, and whether each plays.
fn places(first: &Member, second: &Member) -> ((f64, bool), (f64, bool), f64) {
    let now = Instant::now();
    let (one, other) = (first.place(now), second.place(now));
    (one, other, (one.0 - other.0).abs())
}

fn user(name: &str, otherwise: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| otherwise.to_owned())
}

/// How far apart two members may be once they had time to get into step: the authority
/// leaves a tenth of a second alone, and a player says where it is a few times a second.
const IN_STEP: f64 = 0.25;
/// And how far apart when both stand: less than a picture of the film lasts, at 24 a
/// second.
const FRAME: f64 = 0.04;

#[tokio::test]
async fn two_members_with_mpv_itself_play_as_one() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let name = user("BLITFIN_TEST_USER", "spike");
    let password = user("BLITFIN_TEST_PASSWORD", "spike");
    let mut first = Member::new(&server, "blitfin-live-mpv-a", &name, &password).await;
    let name = user("BLITFIN_TEST_GUEST", "guest");
    let password = user("BLITFIN_TEST_GUEST_PASSWORD", "guest-69e92ddc");
    let mut second = Member::new(&server, "blitfin-live-mpv-b", &name, &password).await;

    // Minutes long, so that a seek has somewhere to go.
    let films = ItemQuery {
        kinds: vec![ItemKind::Movie],
        recursive: true,
        sort: Some(SortBy::Name),
        ..ItemQuery::default()
    };
    let films = first.client.items(&films).await.unwrap().items;
    let long = Duration::from_secs(300);
    let film = films
        .iter()
        .find(|film| film.runtime.is_some_and(|runtime| runtime > long))
        .expect("a film of five minutes or more");

    first.client.new_group("mpv live test").await.unwrap();
    let groups = second.client.groups().await.unwrap();
    let group = groups.iter().find(|group| group.name == "mpv live test");
    second.client.join_group(group.unwrap().id).await.unwrap();
    pass(&mut first, &mut second, Duration::from_secs(1)).await;

    // One picks: both load it, wait, say they are ready, and are told to play.
    let picked = [film.id.clone()];
    first
        .client
        .group_play(&picked, 0, Duration::ZERO)
        .await
        .unwrap();
    pass(&mut first, &mut second, Duration::from_secs(7)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("played: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1, "both play: {one:?} {other:?}");
    assert!(one.0 > 3. && other.0 > 3., "and have: {one:?} {other:?}");
    assert!(apart < IN_STEP, "{apart} s apart");
    assert_eq!(first.asked, ["ready"]);
    assert_eq!(second.asked, ["ready"]);

    // One pauses: the group is asked, and both stand at one picture.
    first.press(PlaybackCommand::Pause);
    pass(&mut first, &mut second, Duration::from_secs(2)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("paused: {one:?} {other:?}, {apart:.3} s apart");
    assert!(!one.1 && !other.1, "both stand: {one:?} {other:?}");
    assert!(apart < FRAME, "{apart} s apart");
    assert_eq!(first.asked.last(), Some(&"pause"));

    // The other plays on.
    let stood = one.0;
    second.press(PlaybackCommand::Play);
    pass(&mut first, &mut second, Duration::from_secs(5)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("played on: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1, "both play: {one:?} {other:?}");
    assert!(one.0 > stood + 2., "from where they stood: {one:?}");
    assert!(apart < IN_STEP, "{apart} s apart");

    // And goes two minutes in: both go there, say when they can, and play on together.
    second.press(PlaybackCommand::Seek(Duration::from_secs(120)));
    pass(&mut first, &mut second, Duration::from_secs(7)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("sought: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1, "both play: {one:?} {other:?}");
    assert!((120. ..135.).contains(&one.0), "two minutes in: {one:?}");
    assert!(apart < IN_STEP, "{apart} s apart");
    assert!(second.asked.contains(&"seek"), "{:?}", second.asked);

    // A speed of one's own is not for a group.
    first.press(PlaybackCommand::SetRate(1.5));
    pass(&mut first, &mut second, Duration::from_secs(1)).await;
    assert!((first.session.state().rate - 1.5).abs() > 0.2);

    // Something short instead, so that its end comes: an episode of twenty seconds.
    let episodes = ItemQuery {
        kinds: vec![ItemKind::Episode],
        recursive: true,
        sort: Some(SortBy::Name),
        limit: Some(2),
        ..ItemQuery::default()
    };
    let episodes = first.client.items(&episodes).await.unwrap().items;
    let short = [episodes[0].id.clone()];
    first
        .client
        .group_play(&short, 0, Duration::ZERO)
        .await
        .unwrap();
    pass(&mut first, &mut second, Duration::from_secs(5)).await;
    let (one, other, apart) = places(&first, &second);
    assert!(one.1 && other.1 && apart < IN_STEP, "{one:?} {other:?}");
    let playing = |member: &Member| member.session.state().current.unwrap();
    let episode = playing(&first);
    assert_eq!(playing(&second), episode);

    // The other adds one to come after it: both have it to come, and what plays plays
    // on, with nothing loaded and nothing asked of the group.
    let (first_asked, second_asked) = (first.asked.len(), second.asked.len());
    let after = [episodes[1].id.clone()];
    second.client.group_add(&after, true).await.unwrap();
    pass(&mut first, &mut second, Duration::from_secs(2)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("added to: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1 && apart < IN_STEP, "{one:?} {other:?}");
    assert!(one.0 > 5., "it played on: {one:?}");
    for member in [&first, &second] {
        assert_eq!(member.session.queue().items().len(), 2);
        assert_eq!(playing(member), episode);
    }
    assert_eq!(
        (first.asked.len(), second.asked.len()),
        (first_asked, second_asked)
    );

    // Near its end, and over it: the group is asked what comes, and both play that, from
    // its start and together.
    let near = Duration::from_secs(15);
    first.press(PlaybackCommand::Seek(near));
    pass(&mut first, &mut second, Duration::from_secs(12)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("went on: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1, "both play: {one:?} {other:?}");
    let next = playing(&first);
    assert!(next != episode && playing(&second) == next);
    assert!(one.0 < 10., "from its start: {one:?}");
    assert!(apart < IN_STEP, "{apart} s apart");
    let asked_next = |member: &Member| member.asked.contains(&"next");
    assert!(asked_next(&first) || asked_next(&second));

    // The same one over and over: at its end both start it again, though each asked the
    // group what comes and the server began it once for each.
    first.client.group_repeat(GroupRepeat::One).await.unwrap();
    pass(&mut first, &mut second, Duration::from_secs(1)).await;
    second.press(PlaybackCommand::Seek(near));
    pass(&mut first, &mut second, Duration::from_secs(13)).await;
    let (one, other, apart) = places(&first, &second);
    eprintln!("went round: {one:?} {other:?}, {apart:.3} s apart");
    assert!(one.1 && other.1, "both play: {one:?} {other:?}");
    assert_eq!((playing(&first), playing(&second)), (next, next));
    assert!(one.0 < 10., "from its start: {one:?}");
    assert!(apart < IN_STEP, "{apart} s apart");

    first.client.leave_group().await.unwrap();
    second.client.leave_group().await.unwrap();
}
