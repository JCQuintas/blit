//! The client against a real server, for what a mock cannot prove: that the server accepts the
//! header and query formats this client sends.
//!
//! Skipped unless `BLITFIN_TEST_SERVER` names the disposable server from `spikes/fixtures`
//! (user "spike", password "spike", two synthetic movies):
//!
//!   BLITFIN_TEST_SERVER=http://127.0.0.1:8096 cargo test -p jellyfin --test live

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{ItemKind, LibraryKind};
use jellyfin::{ClientIdentity, Error, ItemQuery, Jellyfin, ServerClock, SortBy};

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
    assert_eq!((page.total, page.items.len()), (2, 1));
    assert_eq!(page.items[0].name, "Spike 1080p H264 (2026)");
    assert_eq!(page.items[0].kind, ItemKind::Movie);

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
