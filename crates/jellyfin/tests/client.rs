//! The client against answers recorded from a real Jellyfin 12.4 server (`tests/fixtures`,
//! refreshed with `record.py`). A mock server replays them and checks what was asked.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{
    ImageKind, ItemId, ItemImage, ItemKind, Library, LibraryKind, MediaKind, PersonKind,
    PlayerCapabilities, Segment, SegmentKind, SubtitleDelivery, SubtitleFormat, Thumbnails,
    UserData, VideoCapabilities, VideoFormat,
};
use jellyfin::{
    ClientIdentity, Error, ItemQuery, Jellyfin, NowPlaying, Only, PlayMethod, ServerClock,
    ServerTime, Session, SortBy, SubtitleFile, Wanted,
};
use serde_json::{Value, json};
use std::{collections::HashMap, time::Duration};
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{body_json, body_partial_json, method, path, query_param, query_param_is_missing},
};

const ANONYMOUS: &str =
    r#"MediaBrowser Client="Blitfin", Device="Test+Device", DeviceId="device-1", Version="0.1.0""#;
const SIGNED_IN: &str = r#"MediaBrowser Client="Blitfin", Device="Test+Device", DeviceId="device-1", Version="0.1.0", Token="test-token""#;

fn fixture(name: &str) -> Value {
    let path = format!("{}/tests/fixtures/{name}.json", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn recorded(name: &str) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(fixture(name))
}

fn identity() -> ClientIdentity {
    ClientIdentity {
        client: "Blitfin".into(),
        device: "Test Device".into(),
        device_id: "device-1".into(),
        version: "0.1.0".into(),
    }
}

/// GUIDs go into queries hyphenated; the server sends them without hyphens.
fn hyphenated(id: &str) -> String {
    format!(
        "{}-{}-{}-{}-{}",
        &id[..8],
        &id[8..12],
        &id[12..16],
        &id[16..20],
        &id[20..]
    )
}

fn user_id() -> String {
    fixture("authenticate_by_name")["User"]["Id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn authorization_headers(server: &MockServer) -> Vec<String> {
    let requests = server.received_requests().await.unwrap();
    requests
        .iter()
        .map(|request| {
            request.headers["authorization"]
                .to_str()
                .unwrap()
                .to_owned()
        })
        .collect()
}

async fn signed_in(server: &MockServer) -> Jellyfin {
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateByName"))
        .and(body_json(json!({ "Username": "spike", "Pw": "spike" })))
        .respond_with(recorded("authenticate_by_name"))
        .expect(1)
        .mount(server)
        .await;
    let mut client = Jellyfin::new(&server.uri(), identity()).unwrap();
    client.sign_in("spike", "spike").await.unwrap();
    client
}

#[tokio::test]
async fn server_info_needs_no_token() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/System/Info/Public"))
        .respond_with(recorded("system_info_public"))
        .expect(1)
        .mount(&server)
        .await;

    let info = Jellyfin::new(&server.uri(), identity())
        .unwrap()
        .server_info()
        .await
        .unwrap();

    let recorded = fixture("system_info_public");
    assert_eq!(info.id, recorded["Id"]);
    assert_eq!(info.name, recorded["ServerName"]);
    assert_eq!(info.version, "12.4.0");
    assert!(info.setup_complete);
    assert_eq!(authorization_headers(&server).await, [ANONYMOUS]);
}

#[tokio::test]
async fn sign_in_keeps_the_session_and_later_calls_carry_its_token() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;

    let session = client.session().unwrap();
    assert_eq!(session.user_name, "spike");
    assert_eq!(session.user_id, user_id());
    assert_eq!(session.access_token, "test-token");
    assert_eq!(
        session.server_id,
        fixture("authenticate_by_name")["ServerId"]
    );

    Mock::given(method("GET"))
        .and(path("/UserViews"))
        .and(query_param("userId", hyphenated(&user_id())))
        .respond_with(recorded("user_views"))
        .expect(1)
        .mount(&server)
        .await;
    let libraries = client.libraries().await.unwrap();

    let views = fixture("user_views");
    let library = |index: usize, name: &str, kind| Library {
        id: ItemId(views["Items"][index]["Id"].as_str().unwrap().into()),
        name: name.into(),
        kind,
    };
    assert_eq!(
        libraries,
        [
            library(0, "Movies", LibraryKind::Movies),
            library(1, "Shows", LibraryKind::Shows),
            // The many small movies of `make-media.sh`.
            library(2, "Stacks", LibraryKind::Movies)
        ]
    );
    assert_eq!(authorization_headers(&server).await, [ANONYMOUS, SIGNED_IN]);
}

#[tokio::test]
async fn a_code_signs_in_once_somebody_has_let_it_in() {
    let server = MockServer::start().await;
    let state = |let_in: bool| {
        ResponseTemplate::new(200).set_body_json(json!({
            "Authenticated": let_in, "Code": "123456", "Secret": "its-own-side",
            "DeviceId": "device-1", "DeviceName": "Test Device", "AppName": "Blitfin",
            "AppVersion": "0.1.0", "DateAdded": "2026-12-10T20:00:00.0000000Z"
        }))
    };
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Initiate"))
        .respond_with(state(false))
        .expect(1)
        .mount(&server)
        .await;
    // Asked twice: nobody has typed the code the first time.
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Connect"))
        .and(query_param("secret", "its-own-side"))
        .respond_with(state(false))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Connect"))
        .and(query_param("secret", "its-own-side"))
        .respond_with(state(true))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/Users/AuthenticateWithQuickConnect"))
        .and(body_json(json!({ "Secret": "its-own-side" })))
        .respond_with(recorded("authenticate_by_name"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/Users/Me"))
        .respond_with(recorded("users_me"))
        .expect(1)
        .mount(&server)
        .await;
    let mut client = Jellyfin::new(&server.uri(), identity()).unwrap();

    let waiting = client.sign_in_code().await.unwrap();
    assert_eq!(waiting.code, "123456");
    // Its own side of the code is not for anybody's eyes.
    assert!(!format!("{waiting:?}").contains("its-own-side"));
    assert_eq!(client.sign_in_with_code(&waiting).await.unwrap(), None);
    assert!(client.session().is_none());

    let session = client.sign_in_with_code(&waiting).await.unwrap().cloned();
    assert_eq!(session.unwrap().user_name, "spike");
    // Signed in like anybody: what is asked next carries the token.
    client.check_session().await.unwrap();
    assert_eq!(
        authorization_headers(&server).await,
        [ANONYMOUS, ANONYMOUS, ANONYMOUS, ANONYMOUS, SIGNED_IN]
    );
}

#[tokio::test]
async fn a_server_without_codes_and_a_code_it_forgot_are_told_apart() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Initiate"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let client = Jellyfin::new(&server.uri(), identity()).unwrap();
    assert_eq!(client.sign_in_code().await, Err(Error::Unauthorized));

    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/QuickConnect/Initiate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Authenticated": false, "Code": "123456", "Secret": "its-own-side"
        })))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/QuickConnect/Connect"))
        .respond_with(ResponseTemplate::new(404))
        .mount(&server)
        .await;
    let mut client = Jellyfin::new(&server.uri(), identity()).unwrap();
    let waiting = client.sign_in_code().await.unwrap();
    assert_eq!(
        client.sign_in_with_code(&waiting).await,
        Err(Error::NotFound)
    );
}

#[tokio::test]
async fn a_server_that_does_not_answer_is_said_without_the_address_that_was_asked() {
    // Nothing listens there.
    let nowhere = Jellyfin::new("http://127.0.0.1:1", identity()).unwrap();

    let gone = nowhere.server_info().await.unwrap_err();

    let jellyfin::Error::Network(detail) = &gone else {
        panic!("not a failure to reach it: {gone:?}");
    };
    // Neither where it went nor what it asked: a query can carry what is nobody's to read.
    assert!(
        !detail.contains("127.0.0.1") && !detail.contains("System"),
        "{detail}"
    );
}

#[tokio::test]
async fn items_sends_the_query_and_maps_the_answer() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let library = fixture("user_views")["Items"][0]["Id"]
        .as_str()
        .unwrap()
        .to_owned();
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("userId", hyphenated(&user_id())))
        .and(query_param("parentId", hyphenated(&library)))
        .and(query_param("recursive", "true"))
        .and(query_param("includeItemTypes", "Movie"))
        .and(query_param("sortBy", "SortName"))
        .and(query_param("sortOrder", "Ascending"))
        .and(query_param("startIndex", "0"))
        .and(query_param("limit", "50"))
        .and(query_param("fields", "Overview"))
        .respond_with(recorded("items_movies"))
        .expect(1)
        .mount(&server)
        .await;

    let page = client
        .items(&ItemQuery {
            parent: Some(ItemId(library)),
            kinds: vec![ItemKind::Movie],
            recursive: true,
            sort: Some(SortBy::Name),
            limit: Some(50),
            ..ItemQuery::default()
        })
        .await
        .unwrap();

    let recorded = fixture("items_movies");
    assert_eq!((page.start, page.total, page.items.len()), (0, 3, 3));
    let names: Vec<&str> = page.items.iter().map(|item| item.name.as_str()).collect();
    // The server's name sort is numeric-aware: 4 comes before 1080.
    assert_eq!(
        names,
        [
            "Spike 4K HDR10 (2026)",
            "Spike 1080p H264 (2026)",
            "Spike Long 480p (2026)"
        ]
    );
    let first = &page.items[0];
    assert_eq!(first.id.0, recorded["Items"][0]["Id"]);
    assert_eq!(first.kind, ItemKind::Movie);
    assert_eq!(first.production_year, Some(2026));
    // Ticks are 100 ns; the clips are a little over 30 s and 60 s.
    let ticks = |index: usize| recorded["Items"][index]["RunTimeTicks"].as_u64().unwrap();
    assert_eq!(first.runtime, Some(Duration::from_nanos(ticks(0) * 100)));
    assert_eq!(first.runtime.unwrap().as_secs(), 30);
    assert_eq!(page.items[1].runtime.unwrap().as_secs(), 60);
    // The long clip was left half-watched when the answer was recorded.
    let long = &page.items[2];
    assert_eq!(long.runtime, Some(Duration::from_secs(360)));
    assert_eq!(long.user_data.resume_position, Duration::from_secs(90));
    assert!(!long.user_data.played);
    assert_eq!(first.user_data, UserData::default());
    assert_eq!(first.series_name, None);

    // Each clip has a poster and a backdrop; a picture's blur hash is listed under its tag.
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let poster = text(&recorded["Items"][0]["ImageTags"]["Primary"]);
    let backdrop = text(&recorded["Items"][0]["BackdropImageTags"][0]);
    let blurs = &recorded["Items"][0]["ImageBlurHashes"];
    assert_eq!(
        first.primary_image,
        Some(ItemImage {
            item: first.id.clone(),
            blurhash: Some(text(&blurs["Primary"][&poster])),
            tag: poster,
        })
    );
    assert_eq!(
        first.backdrop_image,
        Some(ItemImage {
            item: first.id.clone(),
            blurhash: Some(text(&blurs["Backdrop"][&backdrop])),
            tag: backdrop,
        })
    );
}

/// Answers every listing with one recorded answer and returns what the client made of it.
async fn listed(recording: &str) -> Vec<domain::MediaItem> {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .respond_with(recorded(recording))
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    client.items(&ItemQuery::default()).await.unwrap().items
}

#[tokio::test]
async fn the_folder_for_playlists_is_known_to_be_empty_by_asking_it() {
    let top = fixture("items_top");
    let folder = top["Items"][3]["Id"].as_str().unwrap().to_owned();
    assert_eq!(top["Items"][3]["CollectionType"], "playlists");
    // How many the folder holds, asked for without any of them.
    let holds = |count: u32| {
        Mock::given(method("GET"))
            .and(path("/Items"))
            .and(query_param("parentId", hyphenated(&folder)))
            .and(query_param("limit", "0"))
            .respond_with(ResponseTemplate::new(200).set_body_json(json!({
                "Items": [],
                "TotalRecordCount": count,
                "StartIndex": 0
            })))
            .expect(1)
    };
    let listing = |name: &str| {
        Mock::given(method("GET"))
            .and(path("/Items"))
            .and(query_param_is_missing("parentId"))
            .respond_with(recorded(name))
            .expect(1)
    };

    let server = MockServer::start().await;
    listing("items_top").mount(&server).await;
    holds(0).mount(&server).await;
    let client = signed_in(&server).await;
    let empty = client.empty_playlists_folder().await.unwrap();
    assert_eq!(empty, Some(ItemId(folder.clone())));

    // With a playlist in it there is nothing to leave out.
    let server = MockServer::start().await;
    listing("items_top").mount(&server).await;
    holds(1).mount(&server).await;
    let client = signed_in(&server).await;
    assert_eq!(client.empty_playlists_folder().await.unwrap(), None);

    // Nor where the server lists no such folder: nothing more is asked then.
    let server = MockServer::start().await;
    listing("items_movies").mount(&server).await;
    let client = signed_in(&server).await;
    assert_eq!(client.empty_playlists_folder().await.unwrap(), None);
}

#[tokio::test]
async fn what_opens_and_what_plays_is_told_apart_all_the_way_down() {
    // The top: libraries, and the folder the server keeps for playlists.
    let top = listed("items_top").await;
    let names: Vec<&str> = top.iter().map(|item| item.name.as_str()).collect();
    // In the server's order, which keeps its own folder last whatever the names.
    assert_eq!(names, ["Movies", "Shows", "Stacks", "Playlists"]);
    assert!(
        top.iter()
            .all(|item| item.is_folder && item.playable.is_none())
    );
    assert_eq!(top[0].kind, ItemKind::Folder);
    assert!(top[0].primary_image.is_some());

    // Seasons open too. They have no picture of their own and show their series'.
    let recorded = fixture("items_seasons");
    let seasons = listed("items_seasons").await;
    assert_eq!(seasons.len(), 2);
    let season = &seasons[0];
    assert_eq!((season.kind, season.is_folder), (ItemKind::Season, true));
    assert_eq!(season.playable, None);
    assert_eq!(season.index_number, Some(1));
    assert_eq!(recorded["Items"][0]["ImageTags"], json!({}));
    let series_tag = recorded["Items"][0]["SeriesPrimaryImageTag"]
        .as_str()
        .unwrap();
    let picture = season.primary_image.as_ref().unwrap();
    assert_eq!(picture.item.0, recorded["Items"][0]["SeriesId"]);
    assert_ne!(picture.item, season.id);
    assert_eq!(picture.tag, series_tag);
    assert_eq!(
        picture.blurhash.as_deref(),
        recorded["Items"][0]["ImageBlurHashes"]["Primary"][series_tag].as_str()
    );

    // Episodes play, and have their own picture.
    let episodes = listed("items_episodes").await;
    assert_eq!(episodes.len(), 2);
    let episode = &episodes[1];
    assert_eq!(
        (episode.kind, episode.is_folder),
        (ItemKind::Episode, false)
    );
    assert_eq!(episode.playable, Some(MediaKind::Video));
    assert_eq!(
        (episode.parent_index_number, episode.index_number),
        (Some(1), Some(2))
    );
    assert_eq!(episode.series_name.as_deref(), Some("Spike Show"));
    assert_eq!(episode.primary_image.as_ref().unwrap().item, episode.id);
    // It says which series it is of, which is how the episodes around it are found.
    assert_eq!(episode.series.as_ref(), Some(&picture.item));
    assert_eq!(season.series, episode.series);
}

#[tokio::test]
async fn a_home_screen_has_what_was_left_in_the_middle_and_what_comes_next() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/UserItems/Resume"))
        .and(query_param("userId", hyphenated(&user_id())))
        .and(query_param("mediaTypes", "Video"))
        .and(query_param("limit", "12"))
        .respond_with(recorded("resume_items"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/Shows/NextUp"))
        .and(query_param("userId", hyphenated(&user_id())))
        .and(query_param("enableResumable", "false"))
        .and(query_param("limit", "12"))
        .respond_with(recorded("next_up"))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in(&server).await;

    // The long clip, 90 s in.
    let resume = client.resume_items(12).await.unwrap();
    assert_eq!(resume.len(), 1);
    assert_eq!(resume[0].name, "Spike Long 480p (2026)");
    assert_eq!(resume[0].user_data.resume_position, Duration::from_secs(90));
    assert_eq!(resume[0].playable, Some(MediaKind::Video));

    // The first episode was watched, so the second is next.
    let next = client.next_up(12).await.unwrap();
    assert_eq!(next.len(), 1);
    let episode = &next[0];
    assert_eq!(episode.kind, ItemKind::Episode);
    assert_eq!(episode.series_name.as_deref(), Some("Spike Show"));
    assert_eq!(
        (episode.parent_index_number, episode.index_number),
        (Some(1), Some(2))
    );
    assert!(!episode.user_data.played);
}

#[tokio::test]
async fn a_library_says_what_it_can_be_narrowed_down_by_and_a_listing_is() {
    let server = MockServer::start().await;
    let library = fixture("user_views")["Items"][0]["Id"]
        .as_str()
        .unwrap()
        .to_owned();
    let other = "0123abcd0123abcd0123abcd0123abcd";
    Mock::given(method("GET"))
        .and(path("/Items/Filters"))
        .and(query_param("userId", hyphenated(&user_id())))
        .and(query_param("parentId", hyphenated(&library)))
        .respond_with(recorded("filters_movies"))
        .expect(1)
        .mount(&server)
        .await;
    // An answer with years in no order, and no word of genres.
    Mock::given(method("GET"))
        .and(path("/Items/Filters"))
        .and(query_param("parentId", hyphenated(other)))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(json!({"Years": [1999, 2026, 2011]})),
        )
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param("genres", "Slow"))
        .and(query_param("years", "2026"))
        .and(query_param("nameLessThan", "M"))
        .and(query_param(
            "personIds",
            "dc8cac01-77bf-d268-bccc-66f7bb200520",
        ))
        .respond_with(recorded("items_movies"))
        .expect(1)
        .mount(&server)
        .await;
    // Neither is named unless asked for.
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param_is_missing("genres"))
        .and(query_param_is_missing("years"))
        .and(query_param_is_missing("nameLessThan"))
        .and(query_param_is_missing("personIds"))
        .respond_with(recorded("items_movies"))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in(&server).await;

    let filters = client.filters(&ItemId(library)).await.unwrap();
    assert_eq!(
        filters.genres,
        ["High dynamic range", "Slow", "Test pattern"]
    );
    assert_eq!(filters.years, [2026]);
    let filters = client.filters(&ItemId::from(other)).await.unwrap();
    assert_eq!(filters.genres, Vec::<String>::new());
    assert_eq!(filters.years, [2026, 2011, 1999]);

    let narrowed = ItemQuery {
        genre: Some("Slow".into()),
        year: Some(2026),
        name_before: Some("M".into()),
        person: Some(ItemId::from("dc8cac0177bfd268bccc66f7bb200520")),
        ..ItemQuery::default()
    };
    client.items(&narrowed).await.unwrap();
    client.items(&ItemQuery::default()).await.unwrap();
}

#[tokio::test]
async fn only_some_of_a_listing_is_asked_for_with_a_filter() {
    let server = MockServer::start().await;
    for filter in ["IsUnplayed", "IsFavorite"] {
        Mock::given(method("GET"))
            .and(path("/Items"))
            .and(query_param("filters", filter))
            .respond_with(recorded("items_movies"))
            .expect(1)
            .mount(&server)
            .await;
    }
    // Everything is asked for by naming no filter at all.
    Mock::given(method("GET"))
        .and(path("/Items"))
        .and(query_param_is_missing("filters"))
        .respond_with(recorded("items_movies"))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    for only in [Only::Unplayed, Only::Favorites, Only::Everything] {
        let query = ItemQuery {
            only,
            ..ItemQuery::default()
        };
        client.items(&query).await.unwrap();
    }
}

#[tokio::test]
async fn the_small_pictures_of_a_video_come_by_media_source_and_on_sheets() {
    let server = MockServer::start().await;
    let movie = fixture("item_movie")["Id"].as_str().unwrap().to_owned();
    Mock::given(method("GET"))
        .and(path(format!("/Items/{}", hyphenated(&movie))))
        .and(query_param("userId", hyphenated(&user_id())))
        .respond_with(recorded("item_movie"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/Videos/{movie}/Trickplay/320/1.jpg")))
        .and(query_param("mediaSourceId", movie.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(b"a sheet".to_vec()))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    let item = ItemId::from(movie.as_str());

    // As a server makes them unless told otherwise: one every ten seconds, 320 wide, a
    // hundred to a sheet. The clip is 25 s long.
    let shown = Thumbnails {
        every: Duration::from_secs(10),
        count: 3,
        width: 320,
        height: 180,
        columns: 10,
        rows: 10,
    };
    assert_eq!(
        client.thumbnails(&item).await.unwrap(),
        HashMap::from([(movie.clone(), shown)])
    );
    let sheet = |number| client.thumbnail_sheet(&item, &movie, shown.width, number);
    assert_eq!(sheet(1).await.unwrap(), b"a sheet");
    // One the server does not have.
    assert_eq!(sheet(2).await, Err(Error::NotFound));
    // Unlike an item's other pictures these are asked for with the token, as they have to be.
    assert_eq!(
        authorization_headers(&server).await,
        [ANONYMOUS, SIGNED_IN, SIGNED_IN, SIGNED_IN]
    );

    // A library that makes none: the item says so with nothing under the name.
    let server = MockServer::start().await;
    let mut bare = fixture("item_movie");
    bare["Trickplay"] = json!({});
    Mock::given(method("GET"))
        .and(path(format!("/Items/{}", hyphenated(&movie))))
        .respond_with(ResponseTemplate::new(200).set_body_json(bare))
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    assert_eq!(client.thumbnails(&item).await.unwrap(), HashMap::new());
}

#[tokio::test]
async fn one_item_in_full_has_its_genres_people_and_ratings() {
    let server = MockServer::start().await;
    let movie = "0123abcd0123abcd0123abcd0123abcd";
    Mock::given(method("GET"))
        .and(path(format!("/Items/{}", hyphenated(movie))))
        .and(query_param("userId", hyphenated(&user_id())))
        .respond_with(recorded("item_movie"))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/Items/{}/Similar", hyphenated(movie))))
        .and(query_param("userId", hyphenated(&user_id())))
        .and(query_param("limit", "6"))
        .respond_with(recorded("similar_movie"))
        .expect(1)
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    let movie = ItemId::from(movie);

    let details = client.details(&movie).await.unwrap();
    assert_eq!(details.item.name, "Spike 4K HDR10 (2026)");
    assert_eq!(
        details.item.overview.as_deref(),
        Some("A slow look at the Mandelbrot set, dimmed to six hundred nits.")
    );
    assert_eq!(
        details.tagline.as_deref(),
        Some("Thirty seconds of very bright colours.")
    );
    assert_eq!(details.genres, ["Test pattern", "High dynamic range"]);
    assert_eq!(details.community_rating, Some(8.1));
    assert_eq!(details.official_rating.as_deref(), Some("PG"));
    // What its file holds, and who made it. Its sound says no language.
    assert_eq!(details.studios, ["Blitfin Fixtures"]);
    let picture = details.picture.as_ref().unwrap();
    assert_eq!((picture.width, picture.height), (3840, 2160));
    assert_eq!(picture.range, None);
    assert_eq!(details.audio_languages, Vec::<String>::new());
    let people: Vec<_> = details
        .people
        .iter()
        .map(|person| (person.name.as_str(), person.kind, person.role.as_deref()))
        .collect();
    assert_eq!(
        people,
        [
            ("Ada Example", PersonKind::Actor, Some("The Set")),
            ("Benoit Example", PersonKind::Actor, Some("The Edge")),
            // The server sends a director an empty part.
            ("Grace Example", PersonKind::Director, None),
        ]
    );
    // Each comes with who they are to the server, to ask what else they are in. These have
    // no picture.
    assert_eq!(
        details.people[0].id,
        Some(ItemId::from("dc8cac0177bfd268bccc66f7bb200520"))
    );
    assert!(details.people.iter().all(|person| person.image.is_none()));

    let similar = client.similar(&movie, 6).await.unwrap();
    assert!(!similar.is_empty());
    assert!(similar.iter().all(|item| item.kind == ItemKind::Movie));
    assert!(similar.iter().all(|item| item.id != details.item.id));
}

#[tokio::test]
async fn the_latest_of_a_library_is_asked_for_by_the_library() {
    let server = MockServer::start().await;
    let library = "0123abcd0123abcd0123abcd0123abcd";
    for (recording, limit) in [("latest_movies", "12"), ("latest_shows", "5")] {
        Mock::given(method("GET"))
            .and(path("/Items/Latest"))
            .and(query_param("userId", hyphenated(&user_id())))
            .and(query_param("parentId", hyphenated(library)))
            .and(query_param("limit", limit))
            .respond_with(recorded(recording))
            .expect(1)
            .mount(&server)
            .await;
    }
    let client = signed_in(&server).await;
    let library = ItemId::from(library);

    // The three clips, which play.
    let movies = client.latest(&library, 12).await.unwrap();
    assert_eq!(movies.len(), 3);
    assert!(movies.iter().all(|movie| movie.kind == ItemKind::Movie));
    assert!(
        movies
            .iter()
            .all(|movie| movie.playable == Some(MediaKind::Video))
    );

    // Episodes that came together come as what holds them, which opens: the show when it
    // was all of them, a season when it was that season's (as recorded, the second's, whose
    // files were made again later).
    let shows = client.latest(&library, 5).await.unwrap();
    assert_eq!(shows.len(), 1);
    let latest = &shows[0];
    assert!(latest.is_folder && latest.playable.is_none());
    assert!(matches!(latest.kind, ItemKind::Series | ItemKind::Season));
    let show = match latest.kind {
        ItemKind::Season => latest.series_name.as_deref(),
        _ => Some(latest.name.as_str()),
    };
    assert_eq!(show, Some("Spike Show"));
}

#[tokio::test]
async fn an_item_without_pictures_or_blur_hashes_has_none() {
    let server = MockServer::start().await;
    let mut answer = fixture("items_movies");
    let item = &mut answer["Items"][0];
    item["ImageTags"] = json!({ "Logo": "a-logo" });
    item["BackdropImageTags"] = json!([]);
    // A picture the server has no blur hash for, and no list of them at all.
    let second = &mut answer["Items"][1];
    second.as_object_mut().unwrap().remove("ImageBlurHashes");
    Mock::given(method("GET"))
        .and(path("/Items"))
        .respond_with(ResponseTemplate::new(200).set_body_json(&answer))
        .mount(&server)
        .await;
    let client = signed_in(&server).await;
    let query = ItemQuery {
        recursive: true,
        ..ItemQuery::default()
    };
    let page = client.items(&query).await.unwrap();

    assert_eq!(page.items[0].primary_image, None);
    assert_eq!(page.items[0].backdrop_image, None);
    let poster = page.items[1].primary_image.as_ref().unwrap();
    assert_eq!(poster.tag, answer["Items"][1]["ImageTags"]["Primary"]);
    assert_eq!(poster.blurhash, None);
}

#[tokio::test]
async fn a_picture_is_asked_for_by_tag_and_width() {
    let server = MockServer::start().await;
    let item = ItemId::from("0123abcd");
    Mock::given(method("GET"))
        .and(path("/Items/0123abcd/Images/Primary"))
        .and(query_param("tag", "a tag&more"))
        .and(query_param("maxWidth", "320"))
        .and(query_param("quality", "90"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(vec![0xff, 0xd8, 0xff, 1, 2]))
        .expect(1)
        .mount(&server)
        .await;
    // Nobody has signed in: pictures need no token.
    let client = Jellyfin::new(&server.uri(), identity()).unwrap();

    let picture = client
        .image(&item, ImageKind::Primary, "a tag&more", 320)
        .await
        .unwrap();
    assert_eq!(picture, [0xff, 0xd8, 0xff, 1, 2]);

    // The other kind is not mocked, so the mock server answers 404.
    let missing = client.image(&item, ImageKind::Backdrop, "t", 320).await;
    assert_eq!(missing, Err(Error::NotFound));

    // The address keeps a path the server is reached under.
    let behind = Jellyfin::new("https://example.org/jellyfin/", identity()).unwrap();
    let url = behind
        .image_url(&item, ImageKind::Backdrop, "t", 1280)
        .unwrap();
    assert_eq!(
        url.as_str(),
        "https://example.org/jellyfin/Items/0123abcd/Images/Backdrop?tag=t&maxWidth=1280&quality=90"
    );
}

#[tokio::test]
async fn statuses_become_errors_the_ui_can_act_on() {
    for (status, expected) in [
        (401, Error::Unauthorized),
        (403, Error::Forbidden),
        (404, Error::NotFound),
        (500, Error::Status(500)),
        (503, Error::Status(503)),
    ] {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .respond_with(ResponseTemplate::new(status))
            .mount(&server)
            .await;
        let error = Jellyfin::new(&server.uri(), identity())
            .unwrap()
            .server_info()
            .await
            .unwrap_err();
        assert_eq!(error, expected);
    }
}

#[tokio::test]
async fn an_unreadable_answer_is_a_decode_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_raw("<html>a proxy login page</html>", "application/json"),
        )
        .mount(&server)
        .await;
    let error = Jellyfin::new(&server.uri(), identity())
        .unwrap()
        .server_info()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Decode(_)), "{error:?}");
}

#[tokio::test]
async fn an_unreachable_server_is_a_network_error() {
    // Port 9 (discard) is not listening.
    let error = Jellyfin::new("http://127.0.0.1:9", identity())
        .unwrap()
        .server_info()
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Network(_)), "{error:?}");
}

#[tokio::test]
async fn calls_that_need_a_user_fail_before_anything_is_sent() {
    let server = MockServer::start().await;
    let client = Jellyfin::new(&server.uri(), identity()).unwrap();
    assert_eq!(client.libraries().await.unwrap_err(), Error::NotSignedIn);
    assert_eq!(
        client.items(&ItemQuery::default()).await.unwrap_err(),
        Error::NotSignedIn
    );
    assert_eq!(
        client.check_session().await.unwrap_err(),
        Error::NotSignedIn
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_path_prefix_survives_and_a_trailing_slash_does_not_double() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/jellyfin/System/Info/Public"))
        .respond_with(recorded("system_info_public"))
        .expect(1)
        .mount(&server)
        .await;
    let client = Jellyfin::new(&format!("{}/jellyfin/", server.uri()), identity()).unwrap();
    assert_eq!(client.base_url(), format!("{}/jellyfin", server.uri()));
    client.server_info().await.unwrap();
}

#[test]
fn addresses_that_are_not_http_are_refused() {
    for address in [
        "ftp://media.example",
        "media.example:8096",
        "not an address",
    ] {
        let error = Jellyfin::new(address, identity()).err().unwrap();
        assert!(matches!(error, Error::Invalid(_)), "{address}: {error:?}");
    }
}

#[tokio::test]
async fn a_saved_session_is_resumed_and_checked() {
    let saved = Session {
        user_id: user_id(),
        user_name: "spike".into(),
        server_id: "server".into(),
        access_token: "test-token".into(),
    };
    assert!(
        !format!("{saved:?}").contains("test-token"),
        "the token must not end up in logs"
    );

    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Users/Me"))
        .respond_with(recorded("users_me"))
        .mount(&server)
        .await;
    let mut client = Jellyfin::new(&server.uri(), identity()).unwrap();
    client.resume(saved.clone()).unwrap();
    client.check_session().await.unwrap();
    assert_eq!(authorization_headers(&server).await, [SIGNED_IN]);

    // The same token after the server has revoked it.
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/Users/Me"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let mut client = Jellyfin::new(&server.uri(), identity()).unwrap();
    client.resume(saved).unwrap();
    assert_eq!(
        client.check_session().await.unwrap_err(),
        Error::Unauthorized
    );
}

/// The client is generated from the 12.4 spec but has to keep working against later servers.
#[tokio::test]
async fn additions_from_a_newer_server_do_not_break_a_listing() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let mut answer = fixture("items_movies");
    answer["AddedInALaterVersion"] = json!(true);
    answer["Items"][0]["AddedInALaterVersion"] = json!({ "Nested": 1 });
    answer["Items"][0]["UserData"]["AddedInALaterVersion"] = json!("x");
    answer["Items"][1]["Type"] = json!("KindAddedInALaterVersion");
    answer["Items"][1]["MediaType"] = json!("AlsoNew");
    Mock::given(method("GET"))
        .and(path("/Items"))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer))
        .mount(&server)
        .await;

    let page = client
        .items(&ItemQuery {
            recursive: true,
            ..ItemQuery::default()
        })
        .await
        .unwrap();

    assert_eq!(page.items.len(), 3);
    assert_eq!(page.items[0].kind, ItemKind::Movie);
    assert_eq!(page.items[1].kind, ItemKind::Other);
}

#[tokio::test]
async fn a_clock_sample_carries_both_server_times_and_brackets_the_request() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/GetUtcTime"))
        .respond_with(recorded("utc_time"))
        .expect(1)
        .mount(&server)
        .await;

    let sample = Jellyfin::new(&server.uri(), identity())
        .unwrap()
        .clock_sample()
        .await
        .unwrap();

    let recorded = fixture("utc_time");
    let time = |field: &str| {
        recorded[field]
            .as_str()
            .unwrap()
            .parse::<ServerTime>()
            .unwrap()
    };
    assert_eq!(sample.server_received, time("RequestReceptionTime"));
    assert_eq!(sample.server_sent, time("ResponseTransmissionTime"));
    assert!(sample.sent <= sample.received);

    // The recorded time lands inside the exchange once the sample is in a clock.
    let mut clock = ServerClock::new();
    clock.record(sample);
    let local = clock.to_local(sample.server_received).unwrap();
    assert!(sample.sent <= local && local <= sample.received);
}

/// A player that plays any video file as it is.
fn plays_any_video() -> PlayerCapabilities {
    PlayerCapabilities {
        video: VideoCapabilities {
            direct: vec![VideoFormat::default()],
            converted: None,
        },
        ..PlayerCapabilities::default()
    }
}

#[tokio::test]
async fn subtitles_that_are_files_of_their_own_come_with_where_to_get_them() {
    let recorded = fixture("playback_info_subtitles");
    let id = recorded["MediaSources"][0]["Id"].as_str().unwrap();
    // As recorded, but for the second file, which here is said to be only what is not in
    // the film's language, and for who does not hear.
    let mut answered = recorded.clone();
    let second = &mut answered["MediaSources"][0]["MediaStreams"][1];
    (second["IsForced"], second["IsHearingImpaired"]) = (json!(true), json!(true));
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(id))))
        // The server offers as files what the player said it takes as files.
        .and(body_partial_json(json!({
            "DeviceProfile": { "SubtitleProfiles": [{ "Format": "srt", "Method": "External" }] },
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(answered))
        .expect(1)
        .mount(&server)
        .await;
    let takes_files = PlayerCapabilities {
        subtitles: vec![(SubtitleFormat::Srt, SubtitleDelivery::External)],
        ..plays_any_video()
    };

    let source = client
        .playback_source(&ItemId(id.to_owned()), MediaKind::Video, &takes_files, None)
        .await
        .unwrap();

    let at = |index: u8| {
        format!(
            "{}/Videos/{}/{id}/Subtitles/{index}/0/Stream.srt",
            server.uri(),
            hyphenated(id)
        )
    };
    // Neither has a title of its own: the language says which is which, and the server's
    // line for each ("English - SUBRIP - External") is not taken for one. What the server
    // marks a file as is.
    let file = |index: u8, language: &str, title: Option<&str>, on: bool| SubtitleFile {
        url: at(index),
        language: Some(language.to_owned()),
        title: title.map(str::to_owned),
        on,
        stream: index.into(),
    };
    // Not the video and audio beside them, and without the token the server wrote into each
    // address. The first is the one the server picked for this user.
    assert!(
        recorded
            .to_string()
            .contains("Stream.srt?ApiKey=test-token")
    );
    assert_eq!(recorded["MediaSources"][0]["DefaultSubtitleStreamIndex"], 0);
    assert_eq!(
        source.subtitles,
        [
            file(0, "eng", None, true),
            file(1, "por", Some("Forced · SDH"), false)
        ]
    );
    // The files are numbered before what is inside the clip, whose one audio track is still
    // the first there. No subtitles are inside.
    assert_eq!(recorded["MediaSources"][0]["DefaultAudioStreamIndex"], 3);
    assert_eq!((source.audio_track, source.subtitle_track), (Some(1), None));
    // What the player finds, by the server's numbers: one audio track, and the two files.
    assert_eq!(
        (source.audio_streams, source.subtitle_streams),
        (vec![3], vec![0, 1])
    );
    // And the language each says it is in, in the same order.
    let said = recorded["MediaSources"][0]["MediaStreams"][3]["Language"].as_str();
    assert_eq!(source.audio_languages, [said.map(str::to_owned)]);
    let languages = |said: &[&str]| -> Vec<Option<String>> {
        said.iter()
            .map(|language| Some((*language).to_owned()))
            .collect()
    };
    assert_eq!(source.subtitle_languages, languages(&["eng", "por"]));
}

#[tokio::test]
async fn a_player_that_picks_no_tracks_has_the_first_audio_of_a_file_and_no_more() {
    // An episode with English then Portuguese audio and subtitles inside.
    let recorded = fixture("playback_info_tracks");
    let id = recorded["MediaSources"][0]["Id"].as_str().unwrap();
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(id))))
        // The server is told so, as its own web client tells it of a browser.
        .and(body_partial_json(json!({
            "DeviceProfile": { "CodecProfiles": [{
                "Type": "VideoAudio",
                "Conditions": [{
                    "Condition": "Equals",
                    "Property": "IsSecondaryAudio",
                    "Value": "false",
                    "IsRequired": false,
                }],
            }] },
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(recorded.clone()))
        .expect(1)
        .mount(&server)
        .await;
    let fixed = PlayerCapabilities {
        picks_no_tracks: true,
        ..plays_any_video()
    };

    let source = client
        .playback_source(&ItemId(id.to_owned()), MediaKind::Video, &fixed, None)
        .await
        .unwrap();

    assert_eq!(source.method, PlayMethod::DirectPlay);
    // Of what is inside it finds the first audio, and is told to switch to nothing.
    assert_eq!(
        (source.audio_streams, source.subtitle_streams),
        (vec![1], vec![])
    );
    assert_eq!((source.audio_track, source.subtitle_track), (None, None));
    assert_eq!(source.audio_languages, [Some("eng".to_owned())]);
    // The other audio is the server's to deliver, and there to ask for.
    let offered: Vec<i32> = source.audio_choices.iter().map(|one| one.stream).collect();
    assert_eq!(offered, [1, 2]);
}

#[tokio::test]
async fn the_tracks_the_server_picks_inside_a_file_are_counted_as_a_player_counts() {
    // Recorded for a user who prefers Portuguese audio and always wants Portuguese
    // subtitles, on an episode with English then Portuguese of each inside.
    let recorded = fixture("playback_info_tracks");
    let source = &recorded["MediaSources"][0];
    let id = source["Id"].as_str().unwrap();
    let kinds: Vec<&str> = source["MediaStreams"]
        .as_array()
        .unwrap()
        .iter()
        .map(|stream| stream["Type"].as_str().unwrap())
        .collect();
    assert_eq!(kinds, ["Video", "Audio", "Audio", "Subtitle", "Subtitle"]);
    assert_eq!(
        (
            &source["DefaultAudioStreamIndex"],
            &source["DefaultSubtitleStreamIndex"]
        ),
        (&json!(2), &json!(4))
    );
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let answer = |recorded: &Value| {
        Mock::given(method("POST"))
            .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(id))))
            .respond_with(ResponseTemplate::new(200).set_body_json(recorded.clone()))
            .up_to_n_times(1)
    };
    let ask = || async {
        client
            .playback_source(
                &ItemId(id.to_owned()),
                MediaKind::Video,
                &plays_any_video(),
                None,
            )
            .await
            .unwrap()
    };

    answer(&recorded).mount(&server).await;
    let picked = ask().await;
    assert_eq!(picked.method, PlayMethod::DirectPlay);
    assert_eq!(
        (picked.audio_track, picked.subtitle_track),
        (Some(2), Some(2))
    );
    // They are inside the file: none comes as a file of its own.
    assert_eq!(picked.subtitles, []);
    assert_eq!(
        (picked.audio_streams, picked.subtitle_streams),
        (vec![1, 2], vec![3, 4])
    );
    let languages = |said: &[&str]| -> Vec<Option<String>> {
        said.iter()
            .map(|language| Some((*language).to_owned()))
            .collect()
    };
    assert_eq!(picked.audio_languages, languages(&["eng", "por"]));
    assert_eq!(picked.subtitle_languages, languages(&["eng", "por"]));

    // Where the server names no subtitles, there are none to have on.
    let mut none = recorded.clone();
    none["MediaSources"][0]
        .as_object_mut()
        .unwrap()
        .remove("DefaultSubtitleStreamIndex");
    answer(&none).mount(&server).await;
    let picked = ask().await;
    assert_eq!((picked.audio_track, picked.subtitle_track), (Some(2), None));

    // A conversion has the choice in it: nothing is said about the tracks of a file.
    let mut converted = recorded.clone();
    converted["MediaSources"][0]["SupportsDirectPlay"] = json!(false);
    converted["MediaSources"][0]["TranscodingUrl"] = json!("/videos/x/master.m3u8?ApiKey=t");
    answer(&converted).mount(&server).await;
    let picked = ask().await;
    assert_eq!(picked.method, PlayMethod::Transcode);
    assert_eq!((picked.audio_track, picked.subtitle_track), (None, None));
    // In it is the one audio stream that was picked.
    assert_eq!(
        (picked.audio_streams, picked.subtitle_streams),
        (vec![2], vec![])
    );
    assert_eq!(picked.audio_languages, languages(&["por"]));
    assert_eq!(picked.subtitle_languages, languages(&[]));
    // What else there is to ask for is said all the same.
    let choices: Vec<_> = picked
        .audio_choices
        .iter()
        .map(|choice| (choice.stream, choice.language.as_deref()))
        .collect();
    assert_eq!(choices, [(1, Some("eng")), (2, Some("por"))]);
    assert!(
        picked
            .audio_choices
            .iter()
            .all(|choice| !choice.name.is_empty())
    );

    // Asked for with the other one: the server is told its number and which media source
    // it is of, and the conversion it answers with has that one in it.
    converted["MediaSources"][0]["DefaultAudioStreamIndex"] = json!(1);
    let of = converted["MediaSources"][0]["Id"].clone();
    assert_eq!(json!(picked.media_source_id), of);
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(id))))
        .and(body_partial_json(
            json!({ "AudioStreamIndex": 1, "MediaSourceId": of }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(converted.clone()))
        .expect(1)
        .mount(&server)
        .await;
    let english = client
        .playback_source_with(
            &ItemId(id.to_owned()),
            MediaKind::Video,
            &plays_any_video(),
            None,
            Some(&Wanted {
                source: picked.media_source_id.clone(),
                audio: Some(1),
                subtitles: None,
            }),
        )
        .await
        .unwrap();
    assert_eq!(english.audio_streams, [1]);
    assert_eq!(english.audio_languages, languages(&["eng"]));
    // Nothing in it is subtitles made of pictures.
    assert_eq!((english.drawn_choices, english.drawn), (vec![], None));

    // Subtitles that are pictures, as the server lists those of a DVD in a conversion: it
    // can only draw them in. After what the test server says of such a stream.
    let pictures = json!({
        "Type": "Subtitle", "Index": 5, "Codec": "DVDSUB", "Language": "deu",
        "DisplayTitle": "German - DVDSUB", "IsExternal": false,
        "IsTextSubtitleStream": false, "DeliveryMethod": "Encode"
    });
    let streams = converted["MediaSources"][0]["MediaStreams"].as_array_mut();
    streams.unwrap().push(pictures);
    answer(&converted).mount(&server).await;
    let offered = ask().await;
    let drawable: Vec<_> = offered
        .drawn_choices
        .iter()
        .map(|choice| {
            (
                choice.stream,
                choice.name.as_str(),
                choice.language.as_deref(),
            )
        })
        .collect();
    assert_eq!(drawable, [(5, "German - DVDSUB", Some("deu"))]);
    assert_eq!(offered.drawn, None);
    // They are no track of the player's and no file.
    assert_eq!(offered.subtitle_streams, Vec::<i32>::new());

    // Asked for with them, the server is told so, and says they are on: drawn in.
    converted["MediaSources"][0]["DefaultSubtitleStreamIndex"] = json!(5);
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(id))))
        .and(body_partial_json(
            json!({ "SubtitleStreamIndex": 5, "MediaSourceId": of }),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(converted.clone()))
        .expect(1)
        .mount(&server)
        .await;
    let with = client
        .playback_source_with(
            &ItemId(id.to_owned()),
            MediaKind::Video,
            &plays_any_video(),
            None,
            Some(&Wanted {
                source: offered.media_source_id.clone(),
                audio: None,
                subtitles: Some(5),
            }),
        )
        .await
        .unwrap();
    assert_eq!(with.drawn, Some(5));

    // The same file played as it is: the player draws them, and nothing is the server's.
    let mut whole = converted.clone();
    whole["MediaSources"][0]["SupportsDirectPlay"] = json!(true);
    answer(&whole).mount(&server).await;
    let whole = ask().await;
    assert_eq!(whole.method, PlayMethod::DirectPlay);
    assert_eq!((whole.drawn_choices, whole.drawn), (vec![], None));
    assert_eq!(whole.subtitle_streams, [3, 4, 5]);
    assert_eq!(whole.subtitle_track, Some(3));
}

/// The clip the playback fixtures were recorded for.
fn clip() -> String {
    fixture("playback_info_direct")["MediaSources"][0]["Id"]
        .as_str()
        .unwrap()
        .to_owned()
}

async fn playback_info(server: &MockServer, answer: Value) {
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(&clip()))))
        .respond_with(ResponseTemplate::new(200).set_body_json(answer))
        .mount(server)
        .await;
}

#[tokio::test]
async fn a_playable_file_is_streamed_as_it_is_without_the_token_in_its_address() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    Mock::given(method("POST"))
        .and(path(format!("/Items/{}/PlaybackInfo", hyphenated(&clip()))))
        .and(body_partial_json(json!({
            "UserId": hyphenated(&user_id()),
            "MaxStreamingBitrate": 8_000_000,
            "DeviceProfile": { "MaxStreamingBitrate": 8_000_000, "DirectPlayProfiles": [{ "Type": "Video" }] },
        })))
        .respond_with(recorded("playback_info_direct"))
        .expect(1)
        .mount(&server)
        .await;

    let source = client
        .playback_source(
            &ItemId(clip()),
            MediaKind::Video,
            &plays_any_video(),
            Some(8_000_000),
        )
        .await
        .unwrap();

    let recorded = fixture("playback_info_direct");
    let media_source = &recorded["MediaSources"][0];
    assert_eq!(source.method, PlayMethod::DirectPlay);
    assert!(!source.hls);
    assert_eq!(source.media_source_id, clip());
    assert_eq!(
        source.play_session_id.as_deref(),
        recorded["PlaySessionId"].as_str()
    );
    assert_eq!(
        source.url,
        format!(
            "{}/Videos/{}/stream?static=true&mediaSourceId={}&deviceId=device-1&playSessionId={}&tag={}",
            server.uri(),
            hyphenated(&clip()),
            clip(),
            recorded["PlaySessionId"].as_str().unwrap(),
            media_source["ETag"].as_str().unwrap(),
        )
    );
    // For players that can send headers; the address itself stays free of the token.
    assert_eq!(
        source.headers,
        [("Authorization".to_owned(), SIGNED_IN.to_owned())]
    );
    assert!(
        !format!("{source:?}").contains("test-token"),
        "the token must not end up in logs"
    );
}

#[tokio::test]
async fn music_is_streamed_from_the_audio_endpoint() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    playback_info(&server, fixture("playback_info_direct")).await;
    let source = client
        .playback_source(&ItemId(clip()), MediaKind::Audio, &plays_any_video(), None)
        .await
        .unwrap();
    assert!(
        source.url.starts_with(&format!("{}/Audio/", server.uri())),
        "{}",
        source.url
    );
}

#[tokio::test]
async fn a_conversion_is_played_from_the_address_the_server_gives() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    playback_info(&server, fixture("playback_info_transcode")).await;

    let source = client
        .playback_source(&ItemId(clip()), MediaKind::Video, &plays_any_video(), None)
        .await
        .unwrap();

    let recorded = fixture("playback_info_transcode");
    let address = recorded["MediaSources"][0]["TranscodingUrl"]
        .as_str()
        .unwrap();
    assert!(
        address.starts_with("/videos/") && address.contains("master.m3u8"),
        "{address}"
    );
    assert_eq!(source.method, PlayMethod::Transcode);
    assert!(source.hls);
    assert_eq!(source.url, format!("{}{address}", server.uri()));
    // The server put the token into this address; it must still stay out of logs.
    assert!(source.url.contains("test-token"));
    assert!(
        !format!("{source:?}").contains("test-token"),
        "the token must not end up in logs"
    );
}

#[tokio::test]
async fn a_refusal_from_the_server_says_why() {
    for (code, expected) in [
        ("NoCompatibleStream", Error::NoCompatibleStream),
        ("NotAllowed", Error::Forbidden),
        ("RateLimitExceeded", Error::Status(429)),
        ("ReasonAddedInALaterVersion", Error::NoCompatibleStream),
    ] {
        let server = MockServer::start().await;
        let client = signed_in(&server).await;
        playback_info(
            &server,
            json!({ "MediaSources": [], "PlaySessionId": null, "ErrorCode": code }),
        )
        .await;
        let error = client
            .playback_source(&ItemId(clip()), MediaKind::Video, &plays_any_video(), None)
            .await
            .unwrap_err();
        assert_eq!(error, expected, "{code}");
    }
}

#[tokio::test]
async fn a_source_that_can_be_neither_streamed_nor_converted_is_not_playable() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let mut answer = fixture("playback_info_transcode");
    answer["MediaSources"][0]["TranscodingUrl"] = Value::Null;
    answer["MediaSources"][0]["SupportsTranscoding"] = json!(false);
    playback_info(&server, answer).await;
    let error = client
        .playback_source(&ItemId(clip()), MediaKind::Video, &plays_any_video(), None)
        .await
        .unwrap_err();
    assert_eq!(error, Error::NoCompatibleStream);
}

fn now_playing(position: Duration, paused: bool) -> NowPlaying {
    NowPlaying {
        item: ItemId(clip()),
        media_source_id: clip(),
        play_session_id: Some("session-1".into()),
        method: PlayMethod::Transcode,
        position,
        paused,
        audio_stream: Some(2),
        subtitle_stream: Some(-1),
    }
}

#[tokio::test]
async fn reports_tell_the_server_what_plays_where() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let common = json!({ "ItemId": hyphenated(&clip()), "MediaSourceId": clip(), "PlaySessionId": "session-1" });
    let with = |extra: Value| {
        let mut body = common.clone();
        body.as_object_mut()
            .unwrap()
            .extend(extra.as_object().unwrap().clone());
        body
    };
    for (route, body) in [
        // Positions are in ticks of 100 ns.
        (
            "/Sessions/Playing",
            with(json!({
                "PositionTicks": 0, "IsPaused": false, "PlayMethod": "Transcode",
                "AudioStreamIndex": 2, "SubtitleStreamIndex": -1,
            })),
        ),
        (
            "/Sessions/Playing/Progress",
            with(json!({
                "PositionTicks": 12_500_000, "IsPaused": true, "PlayMethod": "Transcode",
                "AudioStreamIndex": 2, "SubtitleStreamIndex": -1,
            })),
        ),
        (
            "/Sessions/Playing/Stopped",
            with(json!({ "PositionTicks": 600_000_000 })),
        ),
    ] {
        Mock::given(method("POST"))
            .and(path(route))
            .and(body_partial_json(body))
            .respond_with(ResponseTemplate::new(204))
            .expect(1)
            .mount(&server)
            .await;
    }

    client
        .report_started(&now_playing(Duration::ZERO, false))
        .await
        .unwrap();
    client
        .report_progress(&now_playing(Duration::from_millis(1250), true))
        .await
        .unwrap();
    client
        .report_stopped(&now_playing(Duration::from_secs(60), false))
        .await
        .unwrap();
    // Every report carries the token.
    assert_eq!(
        authorization_headers(&server).await[1..],
        [SIGNED_IN, SIGNED_IN, SIGNED_IN]
    );
}

#[tokio::test]
async fn reports_need_a_signed_in_user() {
    let server = MockServer::start().await;
    let client = Jellyfin::new(&server.uri(), identity()).unwrap();
    let playing = now_playing(Duration::ZERO, false);
    assert_eq!(
        client.report_started(&playing).await.unwrap_err(),
        Error::NotSignedIn
    );
    assert_eq!(
        client.report_progress(&playing).await.unwrap_err(),
        Error::NotSignedIn
    );
    assert_eq!(
        client.report_stopped(&playing).await.unwrap_err(),
        Error::NotSignedIn
    );
    assert!(server.received_requests().await.unwrap().is_empty());
}

// Not recorded: the test server knows of no segments, which only a plugin finds for it. The
// answer is made up after what the server says of itself (the OpenAPI document).
#[tokio::test]
async fn the_segments_of_an_item_come_in_order_and_only_those_with_a_name() {
    let server = MockServer::start().await;
    let client = signed_in(&server).await;
    let movie = "dc8cac0177bfd268bccc66f7bb200520";
    let segment = |kind: &str, from: i64, to: i64| {
        json!({
            "Id": "0b0e3ef4-7d0c-4a0f-9a55-6c1f2d3e4f50",
            "ItemId": hyphenated(movie),
            "Type": kind,
            "StartTicks": from * 10_000_000,
            "EndTicks": to * 10_000_000,
        })
    };
    Mock::given(method("GET"))
        .and(path(format!("/MediaSegments/{}", hyphenated(movie))))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "Items": [
                segment("Outro", 15, 19),
                segment("Unknown", 1, 2),
                segment("Intro", 2, 8),
                // Ends where it starts: nothing to skip.
                segment("Recap", 9, 9),
                // A kind a later server may have.
                segment("Sponsor", 10, 12),
            ],
            "TotalRecordCount": 5,
            "StartIndex": 0,
        })))
        .expect(1)
        .mount(&server)
        .await;

    let seconds = Duration::from_secs;
    assert_eq!(
        client.segments(&ItemId::from(movie)).await.unwrap(),
        [
            Segment {
                kind: SegmentKind::Intro,
                start: seconds(2),
                end: seconds(8)
            },
            Segment {
                kind: SegmentKind::Outro,
                start: seconds(15),
                end: seconds(19)
            },
        ]
    );
}
