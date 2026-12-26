//! The client against a real server, for what a mock cannot prove: that the server accepts the
//! header and query formats this client sends.
//!
//! Skipped unless `BLITFIN_TEST_SERVER` names the disposable server from `spikes/fixtures`
//! (user "spike", password "spike", three synthetic movies):
//!
//!   BLITFIN_TEST_SERVER=http://127.0.0.1:8096 cargo test -p jellyfin --test live
//!
//! Every test signs in as a device of its own. The tests run side by side, and a second sign-in
//! from the same device id makes the server drop that device's earlier token (seen on 12.4.0).

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{
    AudioCodec, Container, ImageKind, ItemId, ItemKind, LibraryKind, MediaKind, PlayerCapabilities,
    SubtitleDelivery, SubtitleFormat, VideoCapabilities, VideoCodec, VideoFormat,
};
use jellyfin::{
    ClientIdentity, Error, GroupMessage, GroupOrder, GroupRepeat, GroupReport, GroupState,
    Incoming, ItemQuery, Jellyfin, Limit, NowPlaying, Only, PlayMethod, PlayOrder, PlaybackSource,
    RemoteCommand, RemoteKey, ServerClock, SocketHandlers, SocketProtocol, SortBy, Wanted,
};

#[tokio::test]
async fn sign_in_and_browse() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    // A device name with everything that could break the Authorization header.
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: r#"José's "test" device, 2+2"#.into(),
        device_id: "blitfin-live-test".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();

    let info = client.server_info().await.unwrap();
    assert!(info.setup_complete);
    assert!(!info.id.is_empty());

    assert_eq!(
        client
            .sign_in("spike", "not the password")
            .await
            .unwrap_err(),
        Error::Unauthorized
    );
    assert!(client.session().is_none());
    client.sign_in("spike", "spike").await.unwrap();
    client.check_session().await.unwrap();

    let libraries = client.libraries().await.unwrap();
    let movies = libraries
        .iter()
        .find(|library| library.kind == LibraryKind::Movies)
        .expect("a movie library");

    // Two kinds exercise a repeated array parameter; descending and limit exercise the rest.
    let page = client
        .items(&ItemQuery {
            parent: Some(movies.id.clone()),
            kinds: vec![ItemKind::Movie, ItemKind::Episode],
            recursive: true,
            sort: Some(SortBy::Name),
            descending: true,
            limit: Some(1),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    assert_eq!((page.total, page.items.len()), (3, 1));
    assert_eq!(page.items[0].name, "Spike Long 480p (2026)");
    assert_eq!(page.items[0].kind, ItemKind::Movie);

    // Every order is one the server takes, and gives the same three movies.
    let mut by = std::collections::HashMap::new();
    for sort in [
        SortBy::Name,
        SortBy::DateAdded,
        SortBy::PremiereDate,
        SortBy::CommunityRating,
    ] {
        let page = client
            .items(&ItemQuery {
                parent: Some(movies.id.clone()),
                sort: Some(sort),
                descending: true,
                ..ItemQuery::default()
            })
            .await
            .unwrap();
        let names: Vec<String> = page.items.into_iter().map(|item| item.name).collect();
        assert_eq!(names.len(), 3, "{sort:?}");
        by.insert(format!("{sort:?}"), names);
    }
    // By when they were added, newest first, is the order "latest" has for the ones it lists.
    let latest = client.latest(&movies.id, 12).await.unwrap();
    let added: Vec<&String> = by["DateAdded"]
        .iter()
        .filter(|name| latest.iter().any(|item| &item.name == *name))
        .collect();
    let latest: Vec<&String> = latest.iter().map(|item| &item.name).collect();
    assert_eq!(added, latest);

    let found = client
        .items(&ItemQuery {
            recursive: true,
            search: Some("4K".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    assert_eq!(found.items.len(), 1);
    assert_eq!(found.items[0].name, "Spike 4K HDR10 (2026)");

    // In full it has what the file next to it says (spikes/fixtures/make-media.sh), and the
    // server finds other movies to be like it.
    let details = client.details(&found.items[0].id).await.unwrap();
    assert_eq!(details.item, found.items[0]);
    assert_eq!(details.genres, ["Test pattern", "High dynamic range"]);
    assert_eq!(details.community_rating, Some(8.1));
    assert_eq!(details.people.len(), 3);
    // What the first of them had a part in: two movies and the show, this movie among them.
    // By name, where the server takes a number for its worth: 4 comes before 1080.
    let ada = &details.people[0];
    assert_eq!(ada.name, "Ada Example");
    let hers = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie, ItemKind::Series],
            person: ada.id.clone(),
            sort: Some(SortBy::Name),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let hers: Vec<&str> = hers.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(
        hers,
        [
            "Spike 4K HDR10 (2026)",
            "Spike 1080p H264 (2026)",
            "Spike Show"
        ]
    );
    let similar = client.similar(&found.items[0].id, 6).await.unwrap();
    assert!(!similar.is_empty());
    assert!(similar.iter().all(|item| item.id != found.items[0].id));
    // The server answers about segments, and has none: nothing on it finds any.
    assert_eq!(client.segments(&found.items[0].id).await.unwrap(), []);
    // What comes next of a series is one of its episodes, whether any was seen or not;
    // none only once all of them were.
    let shows = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Series],
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let show = &shows.items[0];
    // It is in a library, by the id the library has among what is listed at the top.
    let top = client.items(&ItemQuery::default()).await.unwrap();
    let within = client.within(&show.id).await.unwrap();
    let library = top.items.iter().find(|place| within.contains(&place.id));
    assert_eq!(library.map(|library| library.name.as_str()), Some("Shows"));
    if let Some(next) = client.next_in(&show.id).await.unwrap() {
        assert_eq!(next.kind, ItemKind::Episode);
        assert_eq!(next.series.as_ref(), Some(&show.id));
    }
    // A playlist comes as it was put together when no order is asked for, and by name when
    // one is; a collection holds its two movies (spikes/fixtures/jellyfin_setup.py).
    let inside = async |kind: ItemKind, sort: Option<SortBy>| {
        let holders = client
            .items(&ItemQuery {
                recursive: true,
                kinds: vec![kind],
                ..ItemQuery::default()
            })
            .await
            .unwrap();
        assert_eq!(holders.items.len(), 1);
        assert!(holders.items[0].is_folder);
        let query = ItemQuery {
            parent: Some(holders.items[0].id.clone()),
            sort,
            ..ItemQuery::default()
        };
        let held = client.items(&query).await.unwrap().items;
        held.into_iter().map(|item| item.name).collect::<Vec<_>>()
    };
    assert_eq!(
        inside(ItemKind::Playlist, None).await,
        [
            "Spike Show S01E02",
            "Spike Long 480p (2026)",
            "Spike 4K HDR10 (2026)"
        ]
    );
    // (An episode sorts by its numbers, ahead of names.)
    assert_eq!(
        inside(ItemKind::Playlist, Some(SortBy::Name)).await,
        [
            "Spike Show S01E02",
            "Spike 4K HDR10 (2026)",
            "Spike Long 480p (2026)"
        ]
    );
    assert_eq!(
        inside(ItemKind::Collection, Some(SortBy::Name)).await,
        ["Spike 4K HDR10 (2026)", "Spike 1080p H264 (2026)"]
    );
    // By rating and by date the fixtures have a first of their own each.
    assert_eq!(by["CommunityRating"][0], "Spike 4K HDR10 (2026)");
    assert_eq!(by["PremiereDate"][0], "Spike 1080p H264 (2026)");

    // The time endpoint answers, and its times are in order.
    let mut clock = ServerClock::new();
    for _ in 0..3 {
        let sample = client.clock_sample().await.unwrap();
        assert!(sample.server_received <= sample.server_sent);
        clock.record(sample);
    }
    let round_trip = clock.round_trip().unwrap();
    assert!(
        round_trip < std::time::Duration::from_secs(2),
        "{round_trip:?}"
    );
    eprintln!("clock: round trip {round_trip:?}");
}

/// What the server sends for a negotiated source: the status and the first bytes. No header is
/// sent, as from a browser's `<video>`.
async fn fetch_start(source: &PlaybackSource) -> (u16, Vec<u8>) {
    let mut response = reqwest::get(&source.url).await.unwrap();
    let status = response.status().as_u16();
    let start = response
        .chunk()
        .await
        .unwrap()
        .map(|chunk| chunk.to_vec())
        .unwrap_or_default();
    (status, start)
}

#[tokio::test]
async fn playback_negotiation() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-negotiation".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let movies = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie],
            ..ItemQuery::default()
        })
        .await
        .unwrap()
        .items;
    let item = |name: &str| {
        movies
            .iter()
            .find(|movie| movie.name.contains(name))
            .unwrap()
            .id
            .clone()
    };
    let (h264, hevc) = (item("1080p H264"), item("4K HDR10"));

    let hls = VideoFormat {
        containers: vec![Container::Ts],
        video_codecs: vec![VideoCodec::H264],
        audio_codecs: vec![AudioCodec::Aac],
    };
    // Like mpv: anything goes as it is.
    let anything = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: Some(hls.clone()),
        },
        ..PlayerCapabilities::default()
    };
    // Like a browser without HEVC.
    let h264_only = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat {
                containers: vec![Container::Mp4],
                video_codecs: vec![VideoCodec::H264],
                audio_codecs: vec![AudioCodec::Aac],
            }],
            converted: Some(hls),
        },
        ..PlayerCapabilities::default()
    };

    for (what, id) in [("h264", &h264), ("hevc", &hevc)] {
        let source = client
            .playback_source(id, MediaKind::Video, &anything, None)
            .await
            .unwrap();
        eprintln!("anything/{what}: {source:?}");
        assert_eq!(
            (source.method, source.hls),
            (PlayMethod::DirectPlay, false),
            "{what}"
        );
        assert!(source.url.contains("static=true") && !source.url.contains("test-token"));
        assert!(source.play_session_id.is_some());
        let (status, start) = fetch_start(&source).await;
        assert_eq!(status, 200, "{what}");
        // The file itself: an MP4 `ftyp` box for one clip, the Matroska magic for the other.
        let is_file = &start[4..8] == b"ftyp" || start.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]);
        assert!(is_file, "{what}: {:02x?}", &start[..8]);
    }

    let source = client
        .playback_source(&h264, MediaKind::Video, &h264_only, None)
        .await
        .unwrap();
    assert_eq!(source.method, PlayMethod::DirectPlay);

    let source = client
        .playback_source(&hevc, MediaKind::Video, &h264_only, None)
        .await
        .unwrap();
    eprintln!("h264 only/hevc: {source:?}");
    assert_eq!((source.method, source.hls), (PlayMethod::Transcode, true));
    let (status, start) = fetch_start(&source).await;
    assert_eq!(status, 200);
    assert!(
        start.starts_with(b"#EXTM3U"),
        "{:?}",
        String::from_utf8_lossy(&start)
    );

    // A quality limit below the file's bitrate forces a conversion even for a player that could
    // play the file.
    let source = client
        .playback_source(&h264, MediaKind::Video, &anything, Some(1_000_000))
        .await
        .unwrap();
    eprintln!("anything/h264 at 1 Mbit/s: {source:?}");
    assert_eq!((source.method, source.hls), (PlayMethod::Transcode, true));

    // A limit on how wide the picture is: the file of 3840 across comes as a conversion
    // no wider than asked, and the one of 1920 as it is, though the same player would
    // take either whole.
    let no_wider = |width, bitrate| Limit {
        bitrate: Some(bitrate),
        width: Some(width),
    };
    let ask = async |id: &ItemId, limit: Limit| {
        client
            .playback_source_with(id, MediaKind::Video, &anything, limit, None)
            .await
            .unwrap()
    };
    let wide = ask(&hevc, no_wider(1920, 40_000_000)).await;
    eprintln!("anything/hevc no wider than 1920: {wide:?}");
    assert_eq!((wide.method, wide.hls), (PlayMethod::Transcode, true));
    let (status, start) = fetch_start(&wide).await;
    let playlist = String::from_utf8_lossy(&start);
    assert_eq!(status, 200);
    assert!(playlist.contains("RESOLUTION=1920x1080"), "{playlist}");
    let fits = ask(&h264, no_wider(1920, 40_000_000)).await;
    assert_eq!(fits.method, PlayMethod::DirectPlay);
    // One size down, that one is converted too, to its size.
    let smaller = ask(&h264, no_wider(1280, 8_000_000)).await;
    assert_eq!(smaller.method, PlayMethod::Transcode);
    let (_, start) = fetch_start(&smaller).await;
    let playlist = String::from_utf8_lossy(&start);
    assert!(playlist.contains("RESOLUTION=1280x720"), "{playlist}");

    let error = client
        .playback_source(
            &h264,
            MediaKind::Video,
            &PlayerCapabilities::default(),
            None,
        )
        .await
        .unwrap_err();
    assert_eq!(error, Error::NoCompatibleStream);
}

/// What the server itself says this device is playing: `GET /Sessions` in the spec.
async fn server_view(server: &str, client: &Jellyfin, device_id: &str) -> serde_json::Value {
    let token = &client.session().unwrap().access_token;
    let sessions: serde_json::Value = reqwest::Client::new()
        .get(format!("{server}/Sessions"))
        .query(&[("deviceId", device_id)])
        .header("Authorization", format!("MediaBrowser Token=\"{token}\""))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(sessions.as_array().unwrap().len(), 1, "{sessions}");
    sessions[0].clone()
}

#[tokio::test]
async fn reports_show_in_what_the_server_says_is_playing() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let device_id = "blitfin-live-reporting";
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: device_id.into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let found = client
        .items(&ItemQuery {
            recursive: true,
            search: Some("1080p".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items[0].id.clone();
    let plays_anything = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: None,
        },
        ..PlayerCapabilities::default()
    };
    let source = client
        .playback_source(&item, MediaKind::Video, &plays_anything, None)
        .await
        .unwrap();
    let at = |seconds: u64, paused: bool| NowPlaying {
        item: item.clone(),
        media_source_id: source.media_source_id.clone(),
        play_session_id: source.play_session_id.clone(),
        method: source.method,
        position: std::time::Duration::from_secs(seconds),
        paused,
        audio_stream: None,
        subtitle_stream: None,
    };

    client.report_started(&at(3, false)).await.unwrap();
    let view = server_view(&server, &client, device_id).await;
    assert_eq!(view["NowPlayingItem"]["Id"], item.0, "{view}");
    assert_eq!(view["PlayState"]["PositionTicks"], 30_000_000, "{view}");
    assert_eq!(view["PlayState"]["IsPaused"], false);
    assert_eq!(view["PlayState"]["PlayMethod"], "DirectPlay");

    client.report_progress(&at(5, true)).await.unwrap();
    let view = server_view(&server, &client, device_id).await;
    assert_eq!(view["PlayState"]["PositionTicks"], 50_000_000, "{view}");
    assert_eq!(view["PlayState"]["IsPaused"], true);

    client.report_stopped(&at(6, false)).await.unwrap();
    let view = server_view(&server, &client, device_id).await;
    assert!(
        view.get("NowPlayingItem")
            .is_none_or(serde_json::Value::is_null),
        "{view}"
    );
}

/// The whole loop behind "continue watching": what is reported when playback stops is what the
/// server hands back as the place to resume. Needs the six-minute clip: the server keeps a place
/// only for items of five minutes or more, stopped between 5 % and 90 % of the way through.
#[tokio::test]
async fn where_playback_stopped_comes_back_as_the_place_to_resume() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-resume".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let long = || ItemQuery {
        recursive: true,
        search: Some("Long".into()),
        ..ItemQuery::default()
    };
    let item = client.items(&long()).await.unwrap().items[0].id.clone();
    // This one has subtitles in files of their own, and the server picks the first to be on
    // (the user's subtitle mode is the server's "Default"). A player that takes no such files
    // would need them drawn into the picture, which is a conversion, and none is offered here.
    let plays_nothing_but_video = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: None,
        },
        ..PlayerCapabilities::default()
    };
    let refused = client
        .playback_source(&item, MediaKind::Video, &plays_nothing_but_video, None)
        .await;
    assert!(
        matches!(refused, Err(Error::NoCompatibleStream)),
        "{refused:?}"
    );
    let plays_anything = PlayerCapabilities {
        subtitles: vec![(SubtitleFormat::Srt, SubtitleDelivery::External)],
        ..plays_nothing_but_video
    };
    let source = client
        .playback_source(&item, MediaKind::Video, &plays_anything, None)
        .await
        .unwrap();
    assert_eq!(source.method, PlayMethod::DirectPlay);
    let said: Vec<_> = source
        .subtitles
        .iter()
        .map(|file| (file.language.as_deref(), file.on))
        .collect();
    assert_eq!(said, [(Some("eng"), true), (Some("por"), false)]);
    // The file is handed out to whoever asks, as the spec says: nothing but the address.
    for (file, word) in source.subtitles.iter().zip(["Second", "Segundo"]) {
        assert!(!file.url.contains('?'), "nothing in the query");
        let text = reqwest::get(&file.url).await.unwrap().text().await.unwrap();
        assert!(text.contains(&format!("{word} 10")), "{text:.80}");
    }
    let at = |seconds: u64| NowPlaying {
        item: item.clone(),
        media_source_id: source.media_source_id.clone(),
        play_session_id: source.play_session_id.clone(),
        method: source.method,
        position: std::time::Duration::from_secs(seconds),
        paused: false,
        audio_stream: None,
        subtitle_stream: None,
    };

    client.report_started(&at(0)).await.unwrap();
    client.report_stopped(&at(120)).await.unwrap();
    let seen = client.items(&long()).await.unwrap().items.remove(0);
    assert_eq!(
        seen.user_data.resume_position,
        std::time::Duration::from_secs(120)
    );
    assert!(!seen.user_data.played);

    // Stopped within the first 5 %: not worth resuming, the server forgets the place. This also
    // leaves the clip as it was found.
    client.report_started(&at(0)).await.unwrap();
    client.report_stopped(&at(1)).await.unwrap();
    let seen = client.items(&long()).await.unwrap().items.remove(0);
    assert_eq!(seen.user_data.resume_position, std::time::Duration::ZERO);
}

/// The socket against a real server: it lets us in with the header, the keep-alive exchange
/// works, and a change made through the API is pushed to us.
#[tokio::test]
async fn the_socket_stays_up_and_brings_news() {
    use futures_util::{SinkExt as _, StreamExt as _};
    use std::{cell::RefCell, rc::Rc, time::Duration};
    use tokio_tungstenite::tungstenite::{
        Message,
        client::IntoClientRequest as _,
        http::{HeaderName, HeaderValue},
    };

    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-socket".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();

    let request = client.socket_request().unwrap();
    let mut handshake = request.url.as_str().into_client_request().unwrap();
    for (name, value) in &request.headers {
        let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
        handshake
            .headers_mut()
            .insert(name, HeaderValue::from_str(value).unwrap());
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(handshake).await.unwrap();
    let mut protocol = SocketProtocol::new();
    protocol.opened();

    let changes = Rc::new(RefCell::new(Vec::new()));
    let mut handlers = SocketHandlers::new();
    let seen = changes.clone();
    handlers.on("UserDataChanged", move |data| {
        seen.borrow_mut().push(data.clone())
    });
    let mut unclaimed: Vec<Incoming> = Vec::new();

    // Reads until `done`, doing with each message what a real owner of the socket does.
    macro_rules! pump {
        ($what:expr, $done:expr) => {
            tokio::time::timeout(Duration::from_secs(15), async {
                while !$done {
                    let frame = socket.next().await.expect("the socket closed").unwrap();
                    let Message::Text(text) = frame else { continue };
                    let received = protocol.received(text.as_str(), jellyfin_instant());
                    for reply in received.replies {
                        socket.send(Message::text(reply)).await.unwrap();
                    }
                    if let Some(message) = received.message {
                        if !handlers.dispatch(&message) {
                            unclaimed.push(message);
                        }
                    }
                }
            })
            .await
            .unwrap_or_else(|_| panic!("no {} within 15 s", $what))
        };
    }

    // The server opens with how long it waits for a sign of life; the protocol answers.
    pump!("ForceKeepAlive", protocol.next_deadline().is_some());

    // Something changes for this user: the 1080p clip is played and stopped.
    let found = client
        .items(&ItemQuery {
            recursive: true,
            search: Some("1080p".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items[0].id.clone();
    let plays_anything = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: None,
        },
        ..PlayerCapabilities::default()
    };
    let source = client
        .playback_source(&item, MediaKind::Video, &plays_anything, None)
        .await
        .unwrap();
    let at = |seconds: u64| NowPlaying {
        item: item.clone(),
        media_source_id: source.media_source_id.clone(),
        play_session_id: source.play_session_id.clone(),
        method: source.method,
        position: Duration::from_secs(seconds),
        paused: false,
        audio_stream: None,
        subtitle_stream: None,
    };
    client.report_started(&at(0)).await.unwrap();
    client.report_stopped(&at(20)).await.unwrap();

    let about_the_item = |changes: &RefCell<Vec<serde_json::Value>>| {
        changes.borrow().iter().any(|data| {
            data["UserDataList"]
                .as_array()
                .is_some_and(|list| list.iter().any(|entry| entry["ItemId"] == item.0))
        })
    };
    pump!("UserDataChanged for the item", about_the_item(&changes));

    // A keep-alive of our own gets an answer and breaks nothing.
    socket
        .send(Message::text(r#"{"MessageType":"KeepAlive"}"#))
        .await
        .unwrap();
    socket.close(None).await.unwrap();
    eprintln!(
        "socket: {} change(s) pushed, {} message(s) nobody asked for",
        changes.borrow().len(),
        unclaimed.len()
    );
}

/// `web_time::Instant` is `std::time::Instant` outside the browser.
fn jellyfin_instant() -> std::time::Instant {
    std::time::Instant::now()
}

/// Width and height of a JPEG, from its frame header.
fn jpeg_size(bytes: &[u8]) -> Option<(u16, u16)> {
    let mut at = 2;
    while at + 9 < bytes.len() && bytes[at] == 0xff {
        let (marker, length) = (
            bytes[at + 1],
            usize::from(u16::from_be_bytes([bytes[at + 2], bytes[at + 3]])),
        );
        // Start of frame, in any of its codings.
        if matches!(marker, 0xc0..=0xc3) {
            let number = |from: usize| u16::from_be_bytes([bytes[from], bytes[from + 1]]);
            return Some((number(at + 7), number(at + 5)));
        }
        at += 2 + length;
    }
    None
}

/// Needs the posters and backdrops of `spikes/fixtures/make-media.sh` (600x900 and 1280x720).
#[tokio::test]
async fn pictures_come_scaled_down_and_need_no_sign_in() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = |device_id: &str| ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: device_id.into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity("blitfin-live-pictures")).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let page = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie],
            search: Some("Long".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = &page.items[0];
    let poster = item.primary_image.as_ref().expect("a poster");
    let backdrop = item.backdrop_image.as_ref().expect("a backdrop");
    assert!(poster.blurhash.as_ref().is_some_and(|hash| hash.len() >= 6));
    assert!(
        backdrop
            .blurhash
            .as_ref()
            .is_some_and(|hash| hash.len() >= 6)
    );

    // Someone who never signed in gets the pictures too.
    let stranger = Jellyfin::new(&server, identity("blitfin-live-pictures-stranger")).unwrap();
    let size = async |kind, tag: &str, width| {
        let picture = stranger.image(&item.id, kind, tag, width).await.unwrap();
        jpeg_size(&picture)
    };
    assert_eq!(
        size(ImageKind::Primary, &poster.tag, 120).await,
        Some((120, 180))
    );
    assert_eq!(
        size(ImageKind::Backdrop, &backdrop.tag, 320).await,
        Some((320, 180))
    );
    // Never scaled up.
    assert_eq!(
        size(ImageKind::Primary, &poster.tag, 4000).await,
        Some((600, 900))
    );

    let nothing = domain::ItemId::from("0123456789abcdef0123456789abcdef");
    assert_eq!(
        stranger.image(&nothing, ImageKind::Primary, "x", 120).await,
        Err(Error::NotFound)
    );
}

/// One client is told what to do by another, through the server: what the server makes of the
/// requests on their way to the socket is what [`RemoteCommand::read`] has to understand.
#[tokio::test]
async fn another_client_can_tell_this_one_what_to_do() {
    use futures_util::{SinkExt as _, StreamExt as _};
    use std::time::Duration;
    use tokio_tungstenite::tungstenite::{
        Message,
        client::IntoClientRequest as _,
        http::{HeaderName, HeaderValue},
    };

    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = |device_id: &str| ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: device_id.into(),
        version: "0.1.0".into(),
    };
    let device_id = "blitfin-live-remote";
    let mut client = Jellyfin::new(&server, identity(device_id)).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    client.announce_remote_control().await.unwrap();

    let request = client.socket_request().unwrap();
    let mut handshake = request.url.as_str().into_client_request().unwrap();
    for (name, value) in &request.headers {
        let name = HeaderName::from_bytes(name.as_bytes()).unwrap();
        handshake
            .headers_mut()
            .insert(name, HeaderValue::from_str(value).unwrap());
    }
    let (mut socket, _) = tokio_tungstenite::connect_async(handshake).await.unwrap();
    let mut protocol = SocketProtocol::new();
    protocol.opened();

    // The server now lists this client as one that can be controlled, and with what.
    let session = server_view(&server, &client, device_id).await;
    assert_eq!(session["SupportsRemoteControl"], true, "{session}");
    assert_eq!(session["SupportsMediaControl"], true, "{session}");
    assert_eq!(session["PlayableMediaTypes"], serde_json::json!(["Video"]));
    let commands = session["Capabilities"]["SupportedCommands"].to_string();
    assert!(
        commands.contains("SetVolume") && commands.contains("ToggleMute"),
        "{commands}"
    );
    assert!(
        commands.contains("SetAudioStreamIndex") && commands.contains("SetSubtitleStreamIndex"),
        "{commands}"
    );
    assert!(
        commands.contains("MoveUp") && commands.contains("DisplayMessage"),
        "{commands}"
    );
    let session_id = session["Id"].as_str().unwrap().to_owned();

    // The other client. It asks the way any client does: over HTTP, with its own sign-in.
    let mut other = Jellyfin::new(&server, identity("blitfin-live-remote-controller")).unwrap();
    other.sign_in("spike", "spike").await.unwrap();
    let authorization = format!(
        "MediaBrowser Token=\"{}\"",
        other.session().unwrap().access_token
    );
    let found = other
        .items(&ItemQuery {
            recursive: true,
            search: Some("1080p".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items[0].id.clone();
    let http = reqwest::Client::new();
    let ask = async |path: &str, query: &[(&str, &str)], body: Option<serde_json::Value>| {
        let mut request = http
            .post(format!("{server}/Sessions/{session_id}/{path}"))
            .query(query)
            .header("Authorization", &authorization);
        if let Some(body) = body {
            request = request.json(&body);
        }
        let status = request.send().await.unwrap().status();
        assert!(status.is_success(), "{path}: {status}");
    };
    ask("Playing/Pause", &[], None).await;
    ask("Playing/PlayPause", &[], None).await;
    ask("Playing/Seek", &[("seekPositionTicks", "900000000")], None).await;
    let volume = serde_json::json!({ "Name": "SetVolume", "Arguments": { "Volume": "35" } });
    ask("Command", &[], Some(volume)).await;
    ask(
        "Command",
        &[],
        Some(serde_json::json!({ "Name": "ToggleMute" })),
    )
    .await;
    // Streams by the server's numbers, the way its own web client sends them.
    let audio = serde_json::json!({ "Name": "SetAudioStreamIndex", "Arguments": { "Index": "2" } });
    ask("Command", &[], Some(audio)).await;
    let none = serde_json::json!(
        { "Name": "SetSubtitleStreamIndex", "Arguments": { "Index": "-1" } }
    );
    ask("Command", &[], Some(none)).await;
    // The steps, the keys of the remote the web client shows, text for a search, and a
    // message, which has an address of its own.
    ask("Playing/Rewind", &[], None).await;
    ask("Playing/FastForward", &[], None).await;
    ask(
        "Command",
        &[],
        Some(serde_json::json!({ "Name": "MoveDown" })),
    )
    .await;
    ask(
        "Command",
        &[],
        Some(serde_json::json!({ "Name": "Select" })),
    )
    .await;
    let typed = serde_json::json!({ "Name": "SendString", "Arguments": { "String": "spi" } });
    ask("Command", &[], Some(typed)).await;
    let said =
        serde_json::json!({ "Header": "Dinner", "Text": "In five minutes", "TimeoutMs": 4000 });
    ask("Message", &[], Some(said)).await;
    let play = [
        ("playCommand", "PlayNow"),
        ("itemIds", item.0.as_str()),
        ("startPositionTicks", "50000000"),
    ];
    ask("Playing", &play, None).await;

    // What arrives, in the order it was asked.
    let mut asked = Vec::new();
    let mut unread = Vec::new();
    tokio::time::timeout(Duration::from_secs(15), async {
        while asked.len() < 14 {
            let frame = socket.next().await.expect("the socket closed").unwrap();
            let Message::Text(text) = frame else { continue };
            let received = protocol.received(text.as_str(), jellyfin_instant());
            for reply in received.replies {
                socket.send(Message::text(reply)).await.unwrap();
            }
            if let Some(message) = received.message {
                match RemoteCommand::read(&message) {
                    Some(command) => asked.push(command),
                    None => unread.push(message),
                }
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("only {asked:?} within 15 s; not read: {unread:?}"));
    assert_eq!(
        asked,
        [
            RemoteCommand::Pause,
            RemoteCommand::TogglePause,
            RemoteCommand::Seek(Duration::from_secs(90)),
            RemoteCommand::SetVolume(35),
            RemoteCommand::ToggleMute,
            RemoteCommand::SetAudioStream(2),
            RemoteCommand::SetSubtitleStream(None),
            RemoteCommand::Rewind,
            RemoteCommand::FastForward,
            RemoteCommand::Key(RemoteKey::Down),
            RemoteCommand::Key(RemoteKey::Select),
            RemoteCommand::Type("spi".into()),
            RemoteCommand::Message {
                header: "Dinner".into(),
                text: "In five minutes".into(),
                shown_for: Some(Duration::from_secs(4)),
            },
            RemoteCommand::Play {
                items: vec![item],
                first: 0,
                start: Duration::from_secs(5),
                order: PlayOrder::Now,
            },
        ],
        "not read: {unread:?}"
    );
}

/// Marks go to the server and come back with the item. Uses the show's last episode, which
/// nothing else here plays, and leaves it as it found it.
#[tokio::test]
async fn watched_and_favourite_are_kept_by_the_server() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-marks".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let episode = async || {
        let found = client
            .items(&ItemQuery {
                recursive: true,
                kinds: vec![ItemKind::Episode],
                search: Some("S02E02".into()),
                ..ItemQuery::default()
            })
            .await
            .unwrap();
        found.items.into_iter().next().expect("the last episode")
    };
    let item = episode().await.id;
    let was = episode().await.user_data;

    let marked = client.set_played(&item, true).await.unwrap();
    assert!(marked.played);
    assert!(episode().await.user_data.played);
    let marked = client.set_favorite(&item, true).await.unwrap();
    assert!(marked.favorite && marked.played);
    assert!(episode().await.user_data.favorite);
    // Among the favourites now, and no longer among what is still to watch.
    let listed = async |only| {
        let episodes = client
            .items(&ItemQuery {
                recursive: true,
                kinds: vec![ItemKind::Episode],
                only,
                ..ItemQuery::default()
            })
            .await
            .unwrap();
        episodes.items.iter().any(|episode| episode.id == item)
    };
    assert!(listed(Only::Everything).await);
    assert!(listed(Only::Favorites).await);
    assert!(!listed(Only::Unplayed).await);

    let cleared = client.set_played(&item, false).await.unwrap();
    assert!(!cleared.played && cleared.favorite);
    let cleared = client.set_favorite(&item, false).await.unwrap();
    assert!(!cleared.played && !cleared.favorite);
    assert_eq!(episode().await.user_data, domain::UserData::default());
    assert!(!listed(Only::Favorites).await);
    assert!(listed(Only::Unplayed).await);

    // As it was found.
    if was.played {
        client.set_played(&item, true).await.unwrap();
    }
    if was.favorite {
        client.set_favorite(&item, true).await.unwrap();
    }

    let nothing = domain::ItemId::from("0123456789abcdef0123456789abcdef");
    assert_eq!(
        client.set_played(&nothing, true).await,
        Err(Error::NotFound)
    );
}

#[tokio::test]
async fn a_code_lets_a_second_device_in_once_the_first_says_so() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let device = |id: &str| ClientIdentity {
        client: "Blitfin".into(),
        device: "Live test".into(),
        device_id: id.into(),
        version: "0.1.0".into(),
    };
    // Somebody signed in, on one device.
    let mut first = Jellyfin::new(&server, device("blitfin-live-code-first")).unwrap();
    let user = first.sign_in("spike", "spike").await.unwrap().clone();
    // And a second device, which asks for a code and is nobody until the code is let in.
    let mut second = Jellyfin::new(&server, device("blitfin-live-code-second")).unwrap();
    let waiting = second.sign_in_code().await.unwrap();
    assert!(waiting.code.chars().all(|sign| sign.is_ascii_digit()));
    assert!(waiting.code.len() >= 6, "a code of {}", waiting.code.len());
    assert_eq!(second.sign_in_with_code(&waiting).await.unwrap(), None);

    // The first lets it in, as its user would by typing the code: `AuthorizeQuickConnect` in
    // the spec, which this client has no call for.
    let hyphenated = uuid::Uuid::parse_str(&user.user_id).unwrap().to_string();
    let status = reqwest::Client::new()
        .post(format!("{server}/QuickConnect/Authorize"))
        .query(&[("code", waiting.code.as_str()), ("userId", &hyphenated)])
        .header(
            "Authorization",
            format!("MediaBrowser Token=\"{}\"", user.access_token),
        )
        .send()
        .await
        .unwrap()
        .status();
    assert!(status.is_success(), "{status}");

    let session = second.sign_in_with_code(&waiting).await.unwrap().cloned();
    let session = session.unwrap();
    assert_eq!(session.user_name, "spike");
    assert_eq!(session.user_id, user.user_id);
    assert_ne!(session.access_token, user.access_token);
    second.check_session().await.unwrap();
    // Both are still in, and each is told when it leaves.
    first.check_session().await.unwrap();
    second.sign_out().await.unwrap();
    first.sign_out().await.unwrap();
}

#[tokio::test]
async fn signing_out_ends_the_sign_in_on_the_server() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-sign-out".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    client.check_session().await.unwrap();

    client.sign_out().await.unwrap();
    assert_eq!(client.check_session().await, Err(Error::Unauthorized));
    // Once is enough: the token is no good for saying it again.
    assert_eq!(client.sign_out().await, Err(Error::Unauthorized));
}

/// Needs the small pictures `spikes/fixtures/jellyfin_setup.py` has the server make of the
/// long clip (six minutes, 854x480).
#[tokio::test]
async fn small_pictures_come_on_whole_sheets_and_need_the_sign_in() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = |device_id: &str| ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: device_id.into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity("blitfin-live-thumbnails")).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let page = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie],
            search: Some("Long".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = &page.items[0].id;

    // A file by itself is its own media source.
    let shown = client.thumbnails(item).await.unwrap()[&item.0];
    assert_eq!(
        (shown.every, shown.count, shown.columns, shown.rows),
        (std::time::Duration::from_secs(10), 36, 10, 10)
    );
    assert_eq!((shown.width, shown.height), (320, 178));
    let sheet = client
        .thumbnail_sheet(item, &item.0, shown.width, 0)
        .await
        .unwrap();
    // Thirty-six pictures, and the sheet is still ten by ten of them.
    assert_eq!(jpeg_size(&sheet), Some((3200, 1780)));
    assert_eq!(
        client.thumbnail_sheet(item, &item.0, shown.width, 1).await,
        Err(Error::NotFound)
    );

    let stranger = Jellyfin::new(&server, identity("blitfin-live-thumbnails-stranger")).unwrap();
    assert_eq!(
        stranger
            .thumbnail_sheet(item, &item.0, shown.width, 0)
            .await,
        Err(Error::Unauthorized)
    );
}

/// Needs the genres `spikes/fixtures/make-media.sh` writes next to the three movies: all are
/// "Test pattern", and one each is "High dynamic range" and "Slow". All are of 2026.
#[tokio::test]
async fn a_library_is_narrowed_down_by_genre_and_by_year() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-filters".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let libraries = client.libraries().await.unwrap();
    let movies = &libraries
        .iter()
        .find(|library| library.name == "Movies")
        .unwrap()
        .id;

    let filters = client.filters(movies).await.unwrap();
    assert_eq!(
        filters.genres,
        ["High dynamic range", "Slow", "Test pattern"]
    );
    assert_eq!(filters.years, [2026]);

    let names = async |query: ItemQuery| -> Vec<String> {
        let query = ItemQuery {
            parent: Some(movies.clone()),
            sort: Some(SortBy::Name),
            ..query
        };
        let page = client.items(&query).await.unwrap();
        page.items.into_iter().map(|item| item.name).collect()
    };
    let genre = |name: &str| ItemQuery {
        genre: Some(name.to_owned()),
        ..ItemQuery::default()
    };
    let year = |year| ItemQuery {
        year: Some(year),
        ..ItemQuery::default()
    };
    assert_eq!(names(genre("Slow")).await, ["Spike Long 480p (2026)"]);
    assert_eq!(names(genre("Test pattern")).await.len(), 3);
    assert_eq!(names(year(2026)).await.len(), 3);
    assert_eq!(names(year(2025)).await, Vec::<String>::new());
    // Both at once, and with what is still to watch (asked for as the grid asks).
    let both = ItemQuery {
        year: Some(2026),
        recursive: true,
        kinds: vec![ItemKind::Movie, ItemKind::Series],
        ..genre("High dynamic range")
    };
    assert_eq!(names(both).await, ["Spike 4K HDR10 (2026)"]);
}

/// Needs the 120 small movies `spikes/fixtures/make-media.sh` makes for the library "Stacks":
/// their names, years and genres follow from their places in its list.
#[tokio::test]
async fn many_small_movies_come_in_pages_and_are_narrowed_down() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-stacks".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    let libraries = client.libraries().await.unwrap();
    let stacks = &libraries
        .iter()
        .find(|library| library.name == "Stacks")
        .unwrap()
        .id;
    let ask = async |query: ItemQuery| {
        let query = ItemQuery {
            parent: Some(stacks.clone()),
            sort: Some(SortBy::Name),
            ..query
        };
        let page = client.items(&query).await.unwrap();
        let names: Vec<String> = page.items.into_iter().map(|item| item.name).collect();
        (page.total, names)
    };
    let page = |start| ItemQuery {
        start,
        limit: Some(100),
        ..ItemQuery::default()
    };

    // Two pages of a hundred, as the grid asks. Numbers come first and by their worth.
    let (total, first) = ask(page(0)).await;
    assert_eq!((total, first.len()), (120, 100));
    assert_eq!(
        first[..3],
        ["7 Hills (2001)", "12 Angles (1994)", "Amber Bars (1960)"]
    );
    let (total, rest) = ask(page(100)).await;
    assert_eq!((total, rest.len()), (120, 20));
    assert_eq!(rest.last().map(String::as_str), Some("Zinc Bars (1966)"));
    // An article at the front of a name does not count for where it comes.
    let lantern = first.iter().position(|name| name == "A Lantern (1987)");
    assert_eq!(lantern, Some(56));
    assert_eq!(
        first[55..58],
        [
            "Kelp Burst (2001)",
            "A Lantern (1987)",
            "Lichen Bars (2008)"
        ]
    );

    let filters = client.filters(stacks).await.unwrap();
    assert_eq!(filters.genres.len(), 14);
    assert_eq!(filters.genres[11], "Science fiction");
    assert_eq!(filters.years.len(), 66);
    assert_eq!((filters.years[0], filters.years[65]), (2025, 1960));
    let (total, names) = ask(ItemQuery {
        year: Some(1994),
        ..ItemQuery::default()
    })
    .await;
    assert_eq!(total, 2);
    assert_eq!(names, ["12 Angles (1994)", "Kelp Bars (1994)"]);
    let (total, names) = ask(ItemQuery {
        genre: Some("Western".into()),
        limit: Some(3),
        ..ItemQuery::default()
    })
    .await;
    assert_eq!((total, names.len()), (11, 3));

    // Where a name would come: so many sort before it, whatever the case. Asked for with a
    // limit of one, because none at all is what 0 means to the server.
    let before = |name: &str| ItemQuery {
        name_before: Some(name.to_owned()),
        limit: Some(1),
        ..ItemQuery::default()
    };
    assert_eq!(ask(before("L")).await.0, 56);
    assert_eq!(ask(before("l")).await.0, 56);
    assert_eq!(ask(before("A")).await.0, 2);
    // No name begins with Q: its place is that of the next name there is.
    assert_eq!(ask(before("Q")).await.0, 87);
    assert_eq!(first[87], "Russet Bars (2006)");
    let western = ItemQuery {
        genre: Some("Western".into()),
        ..before("M")
    };
    assert_eq!(ask(western).await.0, 5);
}

#[tokio::test]
async fn a_conversion_comes_with_the_audio_asked_for() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-audio".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    // An episode with English and Portuguese audio, of some 140 000 bits a second.
    let found = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Episode],
            search: Some("S02E02".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items.into_iter().next().expect("the episode").id;
    // In full it says what its file holds: a small picture, and the languages inside.
    let full = client.details(&item).await.unwrap();
    let picture = full.picture.expect("a picture");
    assert_eq!(
        (picture.width, picture.height, picture.range),
        (426, 240, None)
    );
    assert_eq!(full.audio_languages, ["eng", "por"]);
    assert_eq!(full.subtitle_languages, ["eng", "por", "fra", "deu"]);
    let anything = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: Some(VideoFormat {
                containers: vec![Container::Ts],
                video_codecs: vec![VideoCodec::H264],
                audio_codecs: vec![AudioCodec::Aac],
            }),
        },
        ..PlayerCapabilities::default()
    };
    let languages = |source: &PlaybackSource| -> Vec<String> {
        source.audio_languages.iter().flatten().cloned().collect()
    };

    // Under a limit below what the file takes, the server converts, with one audio stream
    // in it, and says what else there is.
    let limit = Some(100_000);
    let converted = client
        .playback_source(&item, MediaKind::Video, &anything, limit)
        .await
        .unwrap();
    assert_eq!(converted.method, PlayMethod::Transcode);
    assert_eq!(converted.audio_streams.len(), 1);
    let offered: Vec<_> = converted.audio_choices.iter().collect();
    let said: Vec<_> = offered
        .iter()
        .map(|choice| choice.language.as_deref())
        .collect();
    assert_eq!(said, [Some("eng"), Some("por")]);
    assert!(offered.iter().all(|choice| !choice.name.is_empty()));

    for choice in offered {
        // Asked for with either, that one is in it.
        let wanted = Wanted {
            source: converted.media_source_id.clone(),
            audio: Some(choice.stream),
            subtitles: None,
        };
        let with = client
            .playback_source_with(&item, MediaKind::Video, &anything, limit, Some(&wanted))
            .await
            .unwrap();
        assert_eq!(with.method, PlayMethod::Transcode);
        assert_eq!(with.audio_streams, [choice.stream]);
        assert_eq!(languages(&with), [choice.language.clone().unwrap()]);
        let named = format!("AudioStreamIndex={}", choice.stream);
        assert!(with.url.contains(&named));

        // The file as it is has both, and starts with the one asked for.
        let whole = client
            .playback_source_with(&item, MediaKind::Video, &anything, None, Some(&wanted))
            .await
            .unwrap();
        assert_eq!(whole.method, PlayMethod::DirectPlay);
        assert_eq!(languages(&whole), ["eng", "por"]);
        let streams = whole.audio_streams.iter();
        let at = streams.clone().position(|stream| *stream == choice.stream);
        let track = at.and_then(|at| u32::try_from(at + 1).ok());
        assert_eq!(whole.audio_track, track);
    }
}

#[tokio::test]
async fn a_player_that_picks_no_tracks_gets_other_audio_and_pictures_converted() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-fixed".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    // An episode with English then Portuguese audio, subtitles of text in both, and ones
    // that are pictures in French and German.
    let found = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Episode],
            search: Some("S02E02".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items.into_iter().next().expect("the episode").id;
    // Much as a browser's player, but for taking any file: of what is inside one it plays
    // the first audio, and it shows subtitles only from WebVTT files beside the video.
    let fixed = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: Some(VideoFormat {
                containers: vec![Container::Mp4],
                video_codecs: vec![VideoCodec::H264],
                audio_codecs: vec![AudioCodec::Aac],
            }),
        },
        subtitles: vec![(SubtitleFormat::Vtt, SubtitleDelivery::External)],
        picks_no_tracks: true,
        ..PlayerCapabilities::default()
    };
    let ask = async |audio: Option<i32>, subtitles: Option<i32>| {
        let found = client.playback_source(&item, MediaKind::Video, &fixed, None);
        let wanted = Wanted {
            source: found.await.unwrap().media_source_id,
            audio,
            subtitles,
        };
        client
            .playback_source_with(&item, MediaKind::Video, &fixed, None, Some(&wanted))
            .await
            .unwrap()
    };

    // With its first audio and no subtitles, the file as it is. The text inside comes as
    // files, in the one format the player reads, and the pictures are there to ask for.
    let whole = ask(Some(1), Some(-1)).await;
    assert_eq!(whole.method, PlayMethod::DirectPlay);
    assert_eq!((whole.audio_track, whole.subtitle_track), (None, None));
    assert_eq!(whole.audio_streams, [1]);
    assert_eq!(whole.subtitle_streams, [3, 4]);
    let files: Vec<i32> = whole.subtitles.iter().map(|file| file.stream).collect();
    assert_eq!(files, [3, 4]);
    let text = reqwest::get(&whole.subtitles[0].url).await.unwrap();
    assert_eq!(text.status().as_u16(), 200);
    assert!(text.text().await.unwrap().starts_with("WEBVTT"));
    let pictures: Vec<i32> = whole.drawn_choices.iter().map(|one| one.stream).collect();
    assert_eq!(pictures, [5, 6]);
    let offered: Vec<i32> = whole.audio_choices.iter().map(|one| one.stream).collect();
    assert_eq!(offered, [1, 2]);

    // The second audio is a conversion with that in it.
    let other = ask(Some(2), Some(-1)).await;
    assert_eq!(other.method, PlayMethod::Transcode);
    assert_eq!(other.audio_streams, [2]);
    assert_eq!(other.audio_languages, [Some("por".to_owned())]);
    assert!(other.url.contains("AudioStreamIndex=2"));
    assert!(other.url.contains("SecondaryAudioNotSupported"));

    // And subtitles that are pictures, one with them drawn into its picture.
    let drawn = ask(Some(1), Some(5)).await;
    assert_eq!(
        (drawn.method, drawn.drawn),
        (PlayMethod::Transcode, Some(5))
    );
    assert!(drawn.url.contains("SubtitleStreamIndex=5"));
}

#[tokio::test]
async fn a_conversion_comes_with_subtitles_drawn_into_its_picture() {
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let identity = ClientIdentity {
        client: "Blitfin".into(),
        device: "live test".into(),
        device_id: "blitfin-live-drawn".into(),
        version: "0.1.0".into(),
    };
    let mut client = Jellyfin::new(&server, identity).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    // An episode with English and Portuguese subtitles of text, and with ones that are
    // pictures (`spikes/fixtures/make_pgs.py`): French as Blu-ray discs have them, German
    // as DVDs do. It takes some 140 000 bits a second.
    let found = client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Episode],
            search: Some("S02E02".into()),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let item = found.items.into_iter().next().expect("the episode").id;
    // A player that shows every kind itself, and reads the ones of a Blu-ray disc from a
    // file as well, as the one for the desktop does.
    let can = PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: Some(VideoFormat {
                containers: vec![Container::Ts],
                video_codecs: vec![VideoCodec::H264],
                audio_codecs: vec![AudioCodec::Aac],
            }),
        },
        subtitles: vec![
            (SubtitleFormat::Srt, SubtitleDelivery::Embedded),
            (SubtitleFormat::Pgs, SubtitleDelivery::Embedded),
            (SubtitleFormat::VobSub, SubtitleDelivery::Embedded),
            (SubtitleFormat::Srt, SubtitleDelivery::External),
            (SubtitleFormat::Pgs, SubtitleDelivery::External),
        ],
        ..PlayerCapabilities::default()
    };

    // As it is, all four are inside the file, and the player's to draw.
    let whole = client
        .playback_source(&item, MediaKind::Video, &can, None)
        .await
        .unwrap();
    assert_eq!(whole.method, PlayMethod::DirectPlay);
    assert_eq!(whole.subtitle_streams, [3, 4, 5, 6]);
    assert_eq!((whole.drawn_choices.len(), whole.drawn), (0, None));

    // Converted, those of text come as files beside it, and so do the pictures of a
    // Blu-ray disc. Those of a DVD do not: they can only be in the picture. Which are on
    // when nothing is asked for is not looked at here: the server goes back to what this
    // user last played the episode with.
    let limit = Some(100_000);
    let converted = client
        .playback_source(&item, MediaKind::Video, &can, limit)
        .await
        .unwrap();
    assert_eq!(converted.method, PlayMethod::Transcode);
    assert_eq!(converted.subtitle_streams, [3, 4, 5]);
    // The file of pictures is what a disc has: it starts with "PG".
    let pictures = &converted.subtitles[2];
    assert_eq!(pictures.language.as_deref(), Some("fra"));
    let file = reqwest::get(&pictures.url).await.unwrap();
    assert_eq!(file.status().as_u16(), 200);
    assert!(file.bytes().await.unwrap().starts_with(b"PG"));
    let offered: Vec<_> = converted
        .drawn_choices
        .iter()
        .map(|choice| (choice.stream, choice.language.as_deref()))
        .collect();
    assert_eq!(offered, [(6, Some("deu"))]);
    assert!(!converted.drawn_choices[0].name.is_empty());

    let ask = async |subtitles: i32, limit: Option<u32>| {
        let wanted = Wanted {
            source: converted.media_source_id.clone(),
            audio: None,
            subtitles: Some(subtitles),
        };
        client
            .playback_source_with(&item, MediaKind::Video, &can, limit, Some(&wanted))
            .await
            .unwrap()
    };
    let on = |source: &PlaybackSource| -> Vec<i32> {
        let files = source.subtitles.iter().filter(|file| file.on);
        files.map(|file| file.stream).collect()
    };
    // Asked for with them, the server says they are on, and the conversion it names is
    // one with them drawn in. No file beside it is on.
    let with = ask(6, limit).await;
    assert_eq!((with.method, with.drawn), (PlayMethod::Transcode, Some(6)));
    assert!(with.url.contains("SubtitleStreamIndex=6"));
    assert!(with.url.contains("SubtitleMethod=Encode"));
    assert_eq!(on(&with), Vec::<i32>::new());
    assert_eq!(fetch_start(&with).await.0, 200);
    // Asked for with ones that come as a file, of text or of pictures, that file is on and
    // nothing is in the picture.
    for stream in [3, 5] {
        let beside = ask(stream, limit).await;
        assert_eq!((beside.drawn, on(&beside)), (None, vec![stream]));
        assert!(!beside.url.contains("SubtitleStreamIndex"));
    }
    // Asked for with none (-1), neither.
    let none = ask(-1, limit).await;
    assert_eq!((none.drawn, on(&none)), (None, vec![]));
    assert!(!none.url.contains("SubtitleStreamIndex"));

    // The file as it is starts with those of a DVD on: the fourth subtitles inside it.
    let whole = ask(6, None).await;
    assert_eq!(whole.method, PlayMethod::DirectPlay);
    assert_eq!((whole.subtitle_track, whole.drawn), (Some(4), None));
}

/// Somebody signed in and with their socket open: a member of a group.
struct Member {
    client: Jellyfin,
    socket: tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    protocol: SocketProtocol,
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
        Self {
            client,
            socket,
            protocol,
        }
    }

    /// The next thing the server says about the group that `wanted` picks out, keeping the
    /// socket up meanwhile.
    async fn until<T>(&mut self, wanted: impl Fn(GroupMessage) -> Option<T>) -> T {
        use futures_util::{SinkExt as _, StreamExt as _};
        use tokio_tungstenite::tungstenite::Message;
        let reading = async {
            loop {
                let frame = self
                    .socket
                    .next()
                    .await
                    .expect("the socket closed")
                    .unwrap();
                let Message::Text(text) = frame else { continue };
                let received = self.protocol.received(text.as_str(), jellyfin_instant());
                for reply in received.replies {
                    self.socket.send(Message::text(reply)).await.unwrap();
                }
                let about_group = received.message.as_ref().and_then(GroupMessage::read);
                if let Some(found) = about_group.and_then(&wanted) {
                    return found;
                }
            }
        };
        let waited = tokio::time::timeout(std::time::Duration::from_secs(15), reading);
        waited.await.expect("the server said nothing of the kind")
    }
}

/// Two users in one group (the second is the one `spikes/fixtures/jellyfin_setup.py`
/// makes): what one asks for, the server tells both, and for playing it names the same
/// moment and the same place to both. This is what
/// [`GroupMessage::read`] has to understand, and what the calls have to send.
#[tokio::test]
async fn every_member_of_a_group_is_told_the_same() {
    use std::time::Duration;
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let mut first = Member::new(&server, "blitfin-live-group-a", "spike", "spike").await;
    let mut second = Member::new(&server, "blitfin-live-group-b", "guest", "guest-69e92ddc").await;
    // Left over from a run that broke off: the server knows this device as in a group.
    let _ = first.client.leave_group().await;
    let _ = second.client.leave_group().await;

    first.client.new_group("live test").await.unwrap();
    let joined = |message| match message {
        GroupMessage::Joined(group) => Some(group),
        _ => None,
    };
    let group = first.until(joined).await;
    assert_eq!(
        (group.name.as_str(), group.state),
        ("live test", GroupState::Idle)
    );
    assert_eq!(group.members, ["spike"]);
    // The other device finds it in the list and joins: it is told the group, the first
    // that somebody came.
    let listed = second.client.groups().await.unwrap();
    assert!(
        listed.iter().any(|listed| listed.id == group.id),
        "{listed:?}"
    );
    second.client.join_group(group.id).await.unwrap();
    assert_eq!(second.until(joined).await.members, ["spike", "guest"]);
    let came = |message| match message {
        GroupMessage::MemberJoined(name) => Some(name),
        _ => None,
    };
    assert_eq!(first.until(came).await, "guest");

    // One picks what to play: both get the queue, with the server's ids for its entries.
    let episodes = first
        .client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Episode],
            sort: Some(SortBy::Name),
            limit: Some(2),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let ids: Vec<_> = episodes.items.iter().map(|item| item.id.clone()).collect();
    let from = Duration::from_secs(3);
    first.client.group_play(&ids, 0, from).await.unwrap();
    let queue = |message| match message {
        GroupMessage::Queue(queue) => Some(queue),
        _ => None,
    };
    let (hers, his) = (first.until(queue).await, second.until(queue).await);
    assert_eq!(hers, his);
    let items: Vec<_> = hers.entries.iter().map(|(_, item)| item.clone()).collect();
    assert_eq!(items, ids);
    assert_eq!(
        (hers.playing, hers.position, hers.is_playing),
        (Some(0), from, false)
    );
    let entry = hers.entries[0].0;

    // Both say they are ready, by the server's clock: both are told to play, at one moment
    // that is still ahead, from where the queue said.
    let mut clock = ServerClock::new();
    clock.record(first.client.clock_sample().await.unwrap());
    let now = |clock: &ServerClock| clock.to_server(jellyfin_instant()).unwrap();
    let ready = |position: Duration, playing: bool| GroupReport {
        at: now(&clock),
        position,
        playing,
        entry,
    };
    let asked = now(&clock);
    first.client.group_ready(ready(from, false)).await.unwrap();
    second.client.group_ready(ready(from, false)).await.unwrap();
    let order = |wanted: GroupOrder| {
        move |message| match message {
            GroupMessage::Command(command) if command.order == wanted => Some(command),
            _ => None,
        }
    };
    let (hers, his) = (
        first.until(order(GroupOrder::Play)).await,
        second.until(order(GroupOrder::Play)).await,
    );
    assert_eq!(hers, his);
    assert_eq!((hers.entry, hers.position), (Some(entry), from));
    assert!(hers.at > asked, "{} is not after {asked}", hers.at);

    // One pauses: both are told, and where the group had got to.
    second.client.group_pause().await.unwrap();
    let (hers, his) = (
        first.until(order(GroupOrder::Pause)).await,
        second.until(order(GroupOrder::Pause)).await,
    );
    assert_eq!(hers, his);
    assert!(hers.position >= from);
    // The other plays on: both are told when, from where they stopped.
    first.client.group_unpause().await.unwrap();
    let (again, too) = (
        first.until(order(GroupOrder::Play)).await,
        second.until(order(GroupOrder::Play)).await,
    );
    assert_eq!(again, too);
    assert_eq!(again.position, hers.position);
    // One goes elsewhere: both are told to go there, and the group waits for them. It
    // plays on afterwards because it was playing: a group that was paused stays so.
    let there = Duration::from_secs(10);
    first.client.group_seek(there).await.unwrap();
    assert_eq!(first.until(order(GroupOrder::Seek)).await.position, there);
    assert_eq!(second.until(order(GroupOrder::Seek)).await.position, there);
    // A member that has to wait for data holds the other back; ready again, both go on.
    second
        .client
        .group_waiting(ready(there, false))
        .await
        .unwrap();
    first.client.group_ready(ready(there, true)).await.unwrap();
    second.client.group_ready(ready(there, true)).await.unwrap();
    let (hers, his) = (
        first.until(order(GroupOrder::Play)).await,
        second.until(order(GroupOrder::Play)).await,
    );
    assert_eq!((hers.at, hers.position), (his.at, there));

    // Somebody who stops watching is not waited for: the other alone is told to play
    // on after a seek. Watching again, they are waited for again.
    second.client.group_follow(false).await.unwrap();
    let on = Duration::from_secs(12);
    first.client.group_seek(on).await.unwrap();
    assert_eq!(first.until(order(GroupOrder::Seek)).await.position, on);
    first.client.group_ready(ready(on, true)).await.unwrap();
    assert_eq!(first.until(order(GroupOrder::Play)).await.position, on);
    second.client.group_follow(true).await.unwrap();

    // The next of the queue, asked for by whoever gets to its end first; asked again for
    // the entry that is over, nothing comes of it.
    first.client.group_next(entry).await.unwrap();
    assert_eq!(first.until(queue).await.playing, Some(1));
    assert_eq!(second.until(queue).await.playing, Some(1));
    second.client.group_next(entry).await.unwrap();
    first
        .client
        .group_ping(Duration::from_millis(12))
        .await
        .unwrap();
    first.client.group_stop().await.unwrap();
    assert_eq!(
        second.until(order(GroupOrder::Stop)).await.order,
        GroupOrder::Stop
    );

    // One leaves: it is told so, the other that somebody went. The last one out ends it.
    second.client.leave_group().await.unwrap();
    let left = |message| matches!(message, GroupMessage::Left).then_some(());
    second.until(left).await;
    let went = |message| match message {
        GroupMessage::MemberLeft(name) => Some(name),
        _ => None,
    };
    assert_eq!(first.until(went).await, "guest");
    first.client.leave_group().await.unwrap();
    first.until(left).await;
    let listed = first.client.groups().await.unwrap();
    assert!(
        listed.iter().all(|listed| listed.id != group.id),
        "{listed:?}"
    );
}

/// What a group has to play is added to while it plays, drawn into another order and gone
/// round: each time every member is told all of it, with what plays still the one that
/// plays. Only what begins something says so ([`jellyfin::GroupQueue::anew`]).
#[tokio::test]
async fn what_a_group_has_to_play_is_added_to_and_goes_round() {
    use std::time::Duration;
    let Ok(server) = std::env::var("BLITFIN_TEST_SERVER") else {
        eprintln!("skipped: BLITFIN_TEST_SERVER is not set");
        return;
    };
    let mut first = Member::new(&server, "blitfin-live-queue-a", "spike", "spike").await;
    let mut second = Member::new(&server, "blitfin-live-queue-b", "guest", "guest-69e92ddc").await;
    let _ = first.client.leave_group().await;
    let _ = second.client.leave_group().await;
    first.client.new_group("live queue").await.unwrap();
    let joined = |message| match message {
        GroupMessage::Joined(group) => Some(group),
        _ => None,
    };
    let group = first.until(joined).await;
    second.client.join_group(group.id).await.unwrap();
    second.until(joined).await;

    let films = first
        .client
        .items(&ItemQuery {
            recursive: true,
            kinds: vec![ItemKind::Movie],
            sort: Some(SortBy::Name),
            limit: Some(3),
            ..ItemQuery::default()
        })
        .await
        .unwrap();
    let ids: Vec<_> = films.items.iter().map(|item| item.id.clone()).collect();
    let queue = |message| match message {
        GroupMessage::Queue(queue) => Some(queue),
        _ => None,
    };
    // What both are told next about the queue: the same, which is what comes back.
    macro_rules! told {
        () => {{
            let (hers, his) = (first.until(queue).await, second.until(queue).await);
            assert_eq!(hers, his);
            hers
        }};
    }
    // Which of `ids` the queue has, in its order.
    let order = |queue: &jellyfin::GroupQueue| -> Vec<usize> {
        let at = |item| ids.iter().position(|id| id == item).unwrap();
        queue.entries.iter().map(|(_, item)| at(item)).collect()
    };
    let play = |message| match message {
        GroupMessage::Command(command) if command.order == GroupOrder::Play => Some(command),
        _ => None,
    };
    let mut clock = ServerClock::new();
    clock.record(first.client.clock_sample().await.unwrap());
    let ready = |entry| GroupReport {
        at: clock.to_server(jellyfin_instant()).unwrap(),
        position: Duration::ZERO,
        playing: false,
        entry,
    };

    // One film, and both play it.
    first
        .client
        .group_play(&ids[..1], 0, Duration::ZERO)
        .await
        .unwrap();
    let begun = told!();
    assert!(begun.anew && !begun.shuffled);
    assert_eq!(begun.repeat, GroupRepeat::Off);
    let entry = begun.entries[0].0;
    first.client.group_ready(ready(entry)).await.unwrap();
    second.client.group_ready(ready(entry)).await.unwrap();
    first.until(play).await;
    second.until(play).await;

    // Another at the end, by the other member, and one more right after what plays: it
    // plays on, and the queue says where it had got to.
    second.client.group_add(&ids[1..2], false).await.unwrap();
    let longer = told!();
    assert_eq!((order(&longer), longer.playing), (vec![0, 1], Some(0)));
    assert!(!longer.anew && longer.is_playing);
    first.client.group_add(&ids[2..3], true).await.unwrap();
    let longer = told!();
    assert_eq!((order(&longer), longer.playing), (vec![0, 2, 1], Some(0)));
    assert!(!longer.anew && longer.is_playing);
    // The entries that were there are the entries they were.
    assert_eq!(longer.entries[0].0, entry);

    // An order that is drawn has what plays first still, and all the rest; taken back, it
    // is the order there was.
    first.client.group_shuffle(true).await.unwrap();
    let drawn = told!();
    assert!(drawn.shuffled && !drawn.anew);
    let mut all = order(&drawn);
    assert_eq!((all[0], drawn.playing), (0, Some(0)));
    all.sort_unstable();
    assert_eq!(all, [0, 1, 2]);
    first.client.group_shuffle(false).await.unwrap();
    let back = told!();
    assert_eq!((order(&back), back.shuffled), (vec![0, 2, 1], false));

    // The same one over and over: its end is the same entry anew, from its start, and
    // waited for as anything that begins is.
    second.client.group_repeat(GroupRepeat::One).await.unwrap();
    let round = told!();
    assert_eq!((round.repeat, round.anew), (GroupRepeat::One, false));
    first.client.group_next(entry).await.unwrap();
    let again = told!();
    assert!(again.anew && !again.is_playing);
    assert_eq!(
        (again.entries[0].0, again.playing, again.position),
        (entry, Some(0), Duration::ZERO)
    );
    // The other member's item ended too and it asks as well: that entry plays still, so
    // the server begins it once more. A member has to put up with being told twice.
    second.client.group_next(entry).await.unwrap();
    let twice = told!();
    assert!(twice.anew);
    assert_eq!((twice.entries[0].0, twice.playing), (entry, Some(0)));
    first.client.group_ready(ready(entry)).await.unwrap();
    second.client.group_ready(ready(entry)).await.unwrap();
    assert_eq!(first.until(play).await.position, Duration::ZERO);
    second.until(play).await;

    // All of it round: the end of one is the next, and asked again for the one that is
    // over nothing comes of it.
    first.client.group_repeat(GroupRepeat::All).await.unwrap();
    assert_eq!(told!().repeat, GroupRepeat::All);
    first.client.group_next(entry).await.unwrap();
    let on = told!();
    assert!(on.anew);
    assert_eq!((order(&on), on.playing), (vec![0, 2, 1], Some(1)));
    second.client.group_next(entry).await.unwrap();
    first.client.group_repeat(GroupRepeat::Off).await.unwrap();
    let off = told!();
    assert_eq!(
        (off.repeat, off.playing, off.anew),
        (GroupRepeat::Off, Some(1), false)
    );

    first.client.leave_group().await.unwrap();
    second.client.leave_group().await.unwrap();
}
