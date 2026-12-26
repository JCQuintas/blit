//! The mpv player on real files (`tests/media`, made by `make.sh`), with no sound and no picture.
//!
//! These run in real time: a test that plays a clip to its end takes as long as the clip.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::MediaKind;
use player::{
    EndReason, LoadRequest, Player, PlayerEvent, SeekTarget, SubMeta, SubtitleStart, Track,
    TrackId, TrackKind, VideoParams,
};
use player_mpv::MpvPlayer;
use std::{
    sync::mpsc::{Receiver, RecvTimeoutError, channel},
    time::{Duration, Instant},
};
use url::Url;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

const PATIENCE: Duration = Duration::from_secs(10);
/// One frame of the test clips (25 fps).
const FRAME: Duration = Duration::from_millis(40);

struct Rig {
    player: MpvPlayer,
    events: Receiver<PlayerEvent>,
}

fn rig() -> Rig {
    let (sender, events) = channel();
    let player = MpvPlayer::without_output(move |event| {
        let _ = sender.send(event);
    })
    .unwrap();
    Rig { player, events }
}

fn clip(name: &str) -> LoadRequest {
    let path = format!("{}/tests/media/{name}", env!("CARGO_MANIFEST_DIR"));
    LoadRequest::new(Url::from_file_path(path).unwrap(), MediaKind::Video)
}

/// The 2 s clip with two audio tracks and a subtitle track.
fn long() -> LoadRequest {
    clip("two-tracks.mkv")
}

/// The 1 s clip.
fn short() -> LoadRequest {
    clip("short.mkv")
}

/// The 3 s clip whose sound is Dolby Digital.
fn surround() -> LoadRequest {
    clip("surround.mkv")
}

fn secs(duration: Duration) -> f64 {
    duration.as_secs_f64()
}

impl Rig {
    /// The first event `pick` makes something of. Everything before it is dropped.
    fn wait<T>(&self, what: &str, mut pick: impl FnMut(PlayerEvent) -> Option<T>) -> T {
        let deadline = Instant::now() + PATIENCE;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            match self.events.recv_timeout(left) {
                Ok(event) => {
                    if let Some(found) = pick(event) {
                        return found;
                    }
                }
                Err(_) => panic!("no {what} within {PATIENCE:?}"),
            }
        }
    }

    /// Every event up to and including the first one `last` accepts.
    fn until(&self, what: &str, last: impl Fn(&PlayerEvent) -> bool) -> Vec<PlayerEvent> {
        let mut seen = Vec::new();
        self.wait(what, |event| {
            let done = last(&event);
            seen.push(event);
            done.then_some(())
        });
        seen
    }

    fn loaded(&self) -> (Option<Duration>, Vec<Track>) {
        self.wait("Loaded", |event| match event {
            PlayerEvent::Loaded { duration, tracks } => Some((duration, tracks)),
            _ => None,
        })
    }

    fn position(&self) -> (Duration, player::Instant) {
        self.wait("PositionChanged", |event| match event {
            PlayerEvent::PositionChanged { pos, at } => Some((pos, at)),
            _ => None,
        })
    }

    /// Everything that arrives within `time`.
    fn during(&self, time: Duration) -> Vec<PlayerEvent> {
        let deadline = Instant::now() + time;
        let mut seen = Vec::new();
        loop {
            match self
                .events
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            {
                Ok(event) => seen.push(event),
                Err(RecvTimeoutError::Timeout) => return seen,
                Err(RecvTimeoutError::Disconnected) => panic!("the player went away"),
            }
        }
    }
}

fn is_end(event: &PlayerEvent) -> bool {
    matches!(event, PlayerEvent::EndOfFile { .. })
}

fn is_loaded(event: &PlayerEvent) -> bool {
    matches!(event, PlayerEvent::Loaded { .. })
}

fn tracks_of(tracks: &[Track], kind: TrackKind) -> Vec<&Track> {
    tracks.iter().filter(|track| track.kind == kind).collect()
}

/// Which audio track is on.
fn audio_choice(tracks: &[Track]) -> Vec<(TrackId, bool)> {
    tracks_of(tracks, TrackKind::Audio)
        .iter()
        .map(|track| (track.id, track.selected))
        .collect()
}

impl Rig {
    /// The first announced track list that `settled` accepts. A change can pass through states
    /// in between (the old track off before the new one is on), and those are announced too.
    fn tracks_when(&self, what: &str, settled: impl Fn(&[Track]) -> bool) -> Vec<Track> {
        self.wait(what, |event| match event {
            PlayerEvent::TracksChanged(tracks) if settled(&tracks) => Some(tracks),
            _ => None,
        })
    }
}

#[test]
fn loading_reports_the_duration_and_the_tracks() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    let (duration, tracks) = rig.loaded();

    assert!((secs(duration.unwrap()) - 2.0).abs() < 0.1, "{duration:?}");

    let video = tracks_of(&tracks, TrackKind::Video);
    assert_eq!(video.len(), 1);
    assert_eq!(video[0].codec.as_deref(), Some("h264"));
    assert!(video[0].selected);

    let audio = tracks_of(&tracks, TrackKind::Audio);
    let described: Vec<_> = audio
        .iter()
        .map(|track| {
            (
                track.id,
                track.title.as_deref(),
                track.language.as_deref(),
                track.selected,
            )
        })
        .collect();
    assert_eq!(
        described,
        [
            (TrackId(1), Some("Tone A"), Some("eng"), true),
            (TrackId(2), Some("Tone B"), Some("por"), false)
        ]
    );
    assert!(
        audio
            .iter()
            .all(|track| track.codec.as_deref() == Some("aac"))
    );

    let subtitles = tracks_of(&tracks, TrackKind::Subtitle);
    assert_eq!(subtitles.len(), 1);
    assert_eq!(subtitles[0].codec.as_deref(), Some("subrip"));
    assert_eq!(subtitles[0].language.as_deref(), Some("eng"));
}

#[test]
fn a_clip_plays_to_its_end_with_the_position_moving_forward() {
    let mut rig = rig();
    rig.player.load(short()).unwrap();
    let events = rig.until("EndOfFile", is_end);

    assert_eq!(
        events.last(),
        Some(&PlayerEvent::EndOfFile {
            reason: EndReason::Eof
        })
    );
    let positions: Vec<Duration> = events
        .iter()
        .filter_map(|event| match event {
            PlayerEvent::PositionChanged { pos, .. } => Some(*pos),
            _ => None,
        })
        .collect();
    // 1 s of playback, reported about four times a second.
    assert!((3..=8).contains(&positions.len()), "{positions:?}");
    assert!(positions.is_sorted(), "{positions:?}");
    assert!(
        positions.last().unwrap() <= &Duration::from_millis(1100),
        "{positions:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );
}

#[test]
fn the_picture_size_is_reported() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    let size = rig.wait("VideoParams", |event| match event {
        PlayerEvent::VideoParams(size) => Some(size),
        _ => None,
    });
    assert_eq!(
        size,
        VideoParams {
            width: 160,
            height: 90
        }
    );
}

#[test]
fn pausing_holds_the_position_and_resuming_moves_on() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();
    rig.position();

    rig.player.set_paused(true);
    rig.wait("Paused(true)", |event| {
        (event == PlayerEvent::Paused(true)).then_some(())
    });
    // Let whatever was in flight when the pause landed arrive.
    rig.during(Duration::from_millis(150));
    let held = rig.player.snapshot();
    assert!(held.paused);
    rig.during(Duration::from_millis(300));
    assert_eq!(rig.player.snapshot().position, held.position);

    rig.player.set_paused(false);
    rig.wait("Paused(false)", |event| {
        (event == PlayerEvent::Paused(false)).then_some(())
    });
    rig.during(Duration::from_millis(300));
    let resumed = rig.player.snapshot();
    assert!(!resumed.paused);
    assert!(
        resumed.position > held.position,
        "{resumed:?} after {held:?}"
    );
}

#[test]
fn a_seek_lands_within_a_frame_and_is_announced() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();
    rig.player.set_paused(true);
    rig.wait("Paused(true)", |event| {
        (event == PlayerEvent::Paused(true)).then_some(())
    });

    // Between two keyframes (one every 0.2 s), so a seek to the nearest keyframe is caught.
    let target = Duration::from_millis(1360);
    rig.player.seek(SeekTarget(target));
    rig.wait("Seeked", |event| {
        (event == PlayerEvent::Seeked).then_some(())
    });
    // The position follows the announcement at once, not at the next quarter second.
    let (position, _) = rig.position();

    let off = secs(position) - secs(target);
    assert!(
        off.abs() <= secs(FRAME),
        "landed {off:+.3} s from the target"
    );
    assert_eq!(rig.player.snapshot().position, position);
}

/// Holds how fast the position moves, compared to the clock over `over`, to the rate asked.
///
/// The player learns of a position a moment after it was true, and that moment is not
/// always as long: between two positions half a second apart, a tenth of a second more
/// before one of them is the whole of what is allowed here. So this looks at every
/// position the player kept, one a frame and not the four a second it reports, from two
/// frames into the file, and takes the middle one of what every two of them at least half
/// of `over` apart say the rate is. A few that came late are outvoted.
fn assert_rate(rig: &Rig, over: Duration, asked: f64) {
    let deadline = Instant::now() + PATIENCE;
    // Seconds of the clock since the first of them, and seconds of the file.
    let mut seen: Vec<(f64, f64)> = Vec::new();
    let mut first_at = None;
    while seen.last().is_none_or(|last| last.0 < secs(over)) {
        assert!(Instant::now() < deadline, "positions stopped: {seen:.3?}");
        let now = rig.player.snapshot();
        if now.position >= FRAME * 2 {
            let at = secs(now.at.duration_since(*first_at.get_or_insert(now.at)));
            if seen.last().is_none_or(|last| last.0 < at) {
                seen.push((at, secs(now.position)));
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    let mut rates: Vec<f64> = Vec::new();
    for (i, earlier) in seen.iter().enumerate() {
        for later in &seen[i + 1..] {
            if later.0 - earlier.0 >= secs(over) / 2. {
                rates.push((later.1 - earlier.1) / (later.0 - earlier.0));
            }
        }
    }
    rates.sort_by(f64::total_cmp);
    let measured = rates[rates.len() / 2];
    assert!(
        (measured / asked - 1.0).abs() < 0.15,
        "asked for {asked}, measured {measured:.3} from (clock, file) {seen:.3?}"
    );
}

/// The second half of the SyncPlay seam test in `crates/player/tests/seams.rs` (plan §5.7).
#[test]
fn the_playback_rate_is_honored() {
    for (rate, over) in [(1.0, 700), (2.0, 500), (0.5, 700)] {
        let mut rig = rig();
        rig.player.set_rate(rate);
        rig.player.load(long()).unwrap();
        rig.loaded();
        assert_rate(&rig, Duration::from_millis(over), rate);
        assert_eq!(rig.player.snapshot().rate, rate);
    }
}

#[test]
fn the_rate_can_change_while_playing() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();
    rig.position();
    rig.player.set_rate(0.5);
    // Skip what was reported at the old rate.
    rig.during(Duration::from_millis(300));
    assert_rate(&rig, Duration::from_millis(600), 0.5);
}

#[test]
fn switching_the_audio_track_is_announced() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();

    rig.player.select_track(TrackKind::Audio, Some(TrackId(2)));
    rig.tracks_when("the second track on", |tracks| {
        audio_choice(tracks) == [(TrackId(1), false), (TrackId(2), true)]
    });

    rig.player.select_track(TrackKind::Audio, None);
    rig.tracks_when("no audio track on", |tracks| {
        audio_choice(tracks) == [(TrackId(1), false), (TrackId(2), false)]
    });

    // Nothing announced ever had both tracks on.
    rig.player.select_track(TrackKind::Audio, Some(TrackId(1)));
    let events = rig.until("the first track on", |event| {
        matches!(event, PlayerEvent::TracksChanged(tracks) if audio_choice(tracks) == [(TrackId(1), true), (TrackId(2), false)])
    });
    for event in &events {
        if let PlayerEvent::TracksChanged(tracks) = event {
            assert!(
                audio_choice(tracks).iter().filter(|(_, on)| *on).count() <= 1,
                "{tracks:?}"
            );
        }
    }
}

#[test]
fn an_audio_request_plays_no_picture() {
    let mut rig = rig();
    let mut request = long();
    request.kind = MediaKind::Audio;
    rig.player.load(request).unwrap();
    let (_, tracks) = rig.loaded();
    assert!(
        tracks_of(&tracks, TrackKind::Video)
            .iter()
            .all(|track| !track.selected),
        "{tracks:?}"
    );
    assert!(
        tracks_of(&tracks, TrackKind::Audio)
            .iter()
            .any(|track| track.selected)
    );
    // It still plays.
    rig.position();
}

#[test]
fn a_request_can_start_in_the_middle_and_choose_its_tracks() {
    let mut rig = rig();
    let mut request = long();
    request.start = Duration::from_millis(1200);
    request.audio_track = Some(TrackId(2));
    rig.player.load(request).unwrap();
    let (_, tracks) = rig.loaded();
    assert_eq!(
        audio_choice(&tracks),
        [(TrackId(1), false), (TrackId(2), true)]
    );
    let (position, _) = rig.position();
    assert!(
        position >= Duration::from_millis(1200) - FRAME,
        "{position:?}"
    );
}

#[test]
fn a_request_says_which_subtitles_a_file_starts_with() {
    let mut rig = rig();
    let mut starts_with = |start| {
        let mut request = long();
        request.subtitle_track = start;
        rig.player.load(request).unwrap();
        let (_, tracks) = rig.loaded();
        let chosen: Vec<TrackId> = tracks_of(&tracks, TrackKind::Subtitle)
            .iter()
            .filter(|track| track.selected)
            .map(|track| track.id)
            .collect();
        chosen
    };
    assert_eq!(starts_with(SubtitleStart::Off), []);
    assert_eq!(starts_with(SubtitleStart::Track(TrackId(1))), [TrackId(1)]);
    // And none again: what one file was started with does not stay for the next.
    assert_eq!(starts_with(SubtitleStart::Off), []);
}

#[test]
fn an_appended_clip_follows_without_a_stop() {
    let mut rig = rig();
    rig.player.load(short()).unwrap();
    rig.loaded();
    rig.player.append(long()).unwrap();

    let events = rig.until("the second Loaded", is_loaded);
    let (ends, rest): (Vec<_>, Vec<_>) = events.iter().partition(|event| is_end(event));
    assert_eq!(
        ends,
        [&PlayerEvent::EndOfFile {
            reason: EndReason::Eof
        }],
        "{events:?}"
    );
    assert!(
        !rest
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );
    let Some(PlayerEvent::Loaded { duration, .. }) = events.last() else {
        unreachable!()
    };
    assert!(
        (secs(duration.unwrap()) - 2.0).abs() < 0.1,
        "the appended clip is the 2 s one"
    );

    // And it plays.
    let (position, _) = rig.position();
    assert!(position < Duration::from_millis(500), "{position:?}");
}

#[test]
fn appending_again_replaces_what_was_appended() {
    let mut rig = rig();
    rig.player.load(short()).unwrap();
    rig.loaded();
    rig.player.append(short()).unwrap();
    rig.player.append(long()).unwrap();

    rig.until("the end of the first clip", is_end);
    let (duration, _) = rig.loaded();
    assert!(
        (secs(duration.unwrap()) - 2.0).abs() < 0.1,
        "only the last appended clip follows"
    );
    // Nothing follows that one.
    let events = rig.until("the end of the second clip", is_end);
    assert!(!events.iter().any(is_loaded));
    assert!(!rig.during(Duration::from_millis(400)).iter().any(is_loaded));
}

#[test]
fn a_clip_taken_back_does_not_play() {
    let mut rig = rig();
    rig.player.load(short()).unwrap();
    rig.loaded();
    rig.player.append(long()).unwrap();
    rig.player.clear_appended();

    let events = rig.until("EndOfFile", is_end);
    assert_eq!(
        events.last(),
        Some(&PlayerEvent::EndOfFile {
            reason: EndReason::Eof
        })
    );
    let after = rig.during(Duration::from_millis(500));
    assert!(!after.iter().any(is_loaded), "{after:?}");
}

#[test]
fn loading_replaces_what_is_playing_and_stop_ends_it() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();

    rig.player.load(short()).unwrap();
    let events = rig.until("the second Loaded", is_loaded);
    assert!(
        events.contains(&PlayerEvent::EndOfFile {
            reason: EndReason::Stopped
        }),
        "{events:?}"
    );

    rig.player.stop();
    let events = rig.until("EndOfFile", is_end);
    assert_eq!(
        events.last(),
        Some(&PlayerEvent::EndOfFile {
            reason: EndReason::Stopped
        })
    );
}

#[test]
fn a_file_that_cannot_be_opened_is_an_error_and_an_end() {
    let mut rig = rig();
    rig.player.load(clip("no-such-file.mkv")).unwrap();
    let events = rig.until("EndOfFile", is_end);
    assert_eq!(
        events.last(),
        Some(&PlayerEvent::EndOfFile {
            reason: EndReason::Error
        })
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );
    assert!(!events.iter().any(is_loaded));
}

#[test]
fn volume_and_mute_raise_no_error() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    rig.loaded();
    rig.player.set_volume(0.5);
    rig.player.set_muted(true);
    rig.player.set_muted(false);
    let events = rig.during(Duration::from_millis(300));
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );
}

fn says_passed(event: &PlayerEvent) -> Option<bool> {
    match event {
        PlayerEvent::AudioPassedThrough(passed) => Some(*passed),
        _ => None,
    }
}

// The audio device of these tests is mpv's null one, which takes whatever it is given: what
// is checked is that mpv opens it for undecoded sound, not that a receiver plays it.
#[test]
fn surround_sound_is_handed_on_undecoded_when_asked_and_only_then() {
    let mut rig = rig();
    assert!(rig.player.can_pass_through());
    rig.player.load(surround()).unwrap();
    rig.loaded();
    let events = rig.during(Duration::from_millis(300));
    assert!(!events.iter().any(|event| says_passed(event).is_some()));

    // Asked in the middle of a file, it takes hold there, and the file plays on.
    rig.player.set_passthrough(true);
    let events = rig.until("the sound passed on", |event| {
        says_passed(event) == Some(true)
    });
    assert!(!events.iter().any(is_end), "{events:?}");
    rig.player.set_passthrough(false);
    let events = rig.until("the sound decoded again", |event| {
        says_passed(event) == Some(false)
    });
    assert!(!events.iter().any(is_end), "{events:?}");
}

#[test]
fn what_was_asked_before_a_file_holds_for_it() {
    let mut rig = rig();
    rig.player.set_passthrough(true);
    rig.player.load(surround()).unwrap();
    let events = rig.until("the sound passed on", |event| {
        says_passed(event) == Some(true)
    });
    assert!(!events.iter().any(is_end), "{events:?}");
}

#[test]
fn sound_of_another_kind_is_decoded_whatever_was_asked() {
    let mut rig = rig();
    rig.player.set_passthrough(true);
    rig.player.load(short()).unwrap();
    let events = rig.until("the end", is_end);
    assert!(!events.iter().any(|event| says_passed(event).is_some()));
}

#[test]
fn a_subtitle_file_of_its_own_becomes_a_track_without_being_switched_to() {
    let mut rig = rig();
    rig.player.load(long()).unwrap();
    let (_, before) = rig.loaded();
    let chosen = |tracks: &[Track]| {
        tracks_of(tracks, TrackKind::Subtitle)
            .iter()
            .find(|track| track.selected)
            .map(|track| track.id)
    };

    let meta = SubMeta {
        title: Some("Extra".into()),
        language: Some("por".into()),
        selected: false,
    };
    rig.player
        .add_external_subtitle(clip("extra.srt").url, meta);
    let tracks = rig.tracks_when("a second subtitle track", |tracks| {
        tracks_of(tracks, TrackKind::Subtitle).len() == 2
    });

    let subtitles = tracks_of(&tracks, TrackKind::Subtitle);
    let added = subtitles
        .iter()
        .find(|track| track.title.as_deref() == Some("Extra"))
        .unwrap();
    assert_eq!(added.language.as_deref(), Some("por"));
    assert_eq!(
        chosen(&tracks),
        chosen(&before),
        "adding a track does not change the choice"
    );

    // Unless it is added to be on. Several asked for at once come in the order asked.
    for (title, selected) in [("On", true), ("Third", false), ("Fourth", false)] {
        let meta = SubMeta {
            title: Some(title.into()),
            selected,
            ..SubMeta::default()
        };
        rig.player
            .add_external_subtitle(clip("extra.srt").url, meta);
    }
    let tracks = rig.tracks_when("three more subtitle tracks", |tracks| {
        tracks_of(tracks, TrackKind::Subtitle).len() == 5
    });
    let added: Vec<_> = tracks_of(&tracks, TrackKind::Subtitle)[1..]
        .iter()
        .map(|track| (track.title.as_deref().unwrap_or_default(), track.selected))
        .collect();
    assert_eq!(
        added,
        [
            ("Extra", false),
            ("On", true),
            ("Third", false),
            ("Fourth", false)
        ]
    );

    // One that comes with no title has none: mpv would call it by its file's name, which
    // is not one. It says that it is a file of its own.
    let meta = SubMeta {
        language: Some("deu".into()),
        ..SubMeta::default()
    };
    rig.player
        .add_external_subtitle(clip("extra.srt").url, meta);
    let tracks = rig.tracks_when("one more subtitle track", |tracks| {
        tracks_of(tracks, TrackKind::Subtitle).len() == 6
    });
    let last = tracks_of(&tracks, TrackKind::Subtitle)[5].clone();
    assert_eq!(
        (last.title.as_deref(), last.language.as_deref()),
        (None, Some("deu"))
    );
    assert!(last.notes.external);

    // One that is not there is said so, later, and nothing else changes.
    rig.player
        .add_external_subtitle(clip("no-such.srt").url, SubMeta::default());
    let problem = rig.wait("a complaint about the missing file", |event| match event {
        PlayerEvent::Error(error) => Some(error.to_string()),
        _ => None,
    });
    assert!(problem.contains("subtitle file"), "{problem}");
    let after = rig.during(Duration::from_millis(300));
    assert!(!after.iter().any(is_end), "{after:?}");
}

#[test]
fn a_surface_cannot_be_attached_before_there_is_a_view() {
    let mut rig = rig();
    assert!(
        rig.player
            .attach_surface(player::VideoSurface::AppKit)
            .is_err()
    );
}

const AUTHORIZATION: &str = r#"MediaBrowser Client="Blitfin", Device="Jos%C3%A9", Token="t0k3n""#;
const TRICKY: &str = r"a,b=c %5% \ \, 'x' [y]";

/// A server with the two clips, and requests for them: `/short.mkv` and `/two-tracks.mkv`.
async fn media_server() -> (MockServer, LoadRequest, LoadRequest) {
    let server = MockServer::start().await;
    let mut requests = Vec::new();
    for name in ["short.mkv", "two-tracks.mkv"] {
        let bytes = std::fs::read(clip(name).url.to_file_path().unwrap()).unwrap();
        Mock::given(method("GET"))
            .and(path(format!("/{name}")))
            .respond_with(ResponseTemplate::new(200).set_body_raw(bytes, "video/x-matroska"))
            .mount(&server)
            .await;
        let url = format!("{}/{name}", server.uri()).parse().unwrap();
        requests.push(LoadRequest::new(url, MediaKind::Video));
    }
    let long = requests.pop().unwrap();
    let short = requests.pop().unwrap();
    (server, short, long)
}

fn with_headers(mut request: LoadRequest) -> LoadRequest {
    request.headers = vec![
        ("Authorization".to_owned(), AUTHORIZATION.to_owned()),
        // Everything that could confuse an option list.
        ("X-Test".to_owned(), TRICKY.to_owned()),
    ];
    request
}

/// (authorization, x-test) of every request the server got for `name`.
async fn headers_for(server: &MockServer, name: &str) -> Vec<(Option<String>, Option<String>)> {
    let header = |request: &wiremock::Request, name: &str| {
        request
            .headers
            .get(name)
            .map(|value| value.to_str().unwrap().to_owned())
    };
    server
        .received_requests()
        .await
        .unwrap()
        .iter()
        .filter(|request| request.url.path().ends_with(name))
        .map(|request| (header(request, "authorization"), header(request, "x-test")))
        .collect()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn headers_go_with_their_own_file_and_no_further() {
    let (server, short, long) = media_server().await;
    let mut rig = rig();

    rig.player.load(with_headers(long)).unwrap();
    rig.loaded();
    // The next file is given none: it must not inherit the token.
    rig.player.load(short).unwrap();
    rig.loaded();

    let sent = headers_for(&server, "two-tracks.mkv").await;
    assert!(!sent.is_empty());
    for (authorization, test) in sent {
        assert_eq!(authorization.as_deref(), Some(AUTHORIZATION));
        assert_eq!(test.as_deref(), Some(TRICKY));
    }
    let sent = headers_for(&server, "short.mkv").await;
    assert!(!sent.is_empty());
    assert_eq!(
        sent.iter()
            .filter(|headers| **headers != (None, None))
            .count(),
        0,
        "{sent:?}"
    );
}

/// Whether a request carries exactly the test's `Authorization` value. Not wiremock's own
/// `header` matcher: that one splits values at commas, and this value has commas.
fn authorized(request: &wiremock::Request) -> bool {
    request
        .headers
        .get("authorization")
        .and_then(|value| value.to_str().ok())
        == Some(AUTHORIZATION)
}

/// A server that answers 401 to any request without the right `Authorization` header:
/// `/short.mkv` and `/two-tracks.mkv`.
async fn guarded_server() -> (MockServer, LoadRequest, LoadRequest) {
    let server = MockServer::start().await;
    let mut requests = Vec::new();
    for name in ["short.mkv", "two-tracks.mkv"] {
        let bytes = std::fs::read(clip(name).url.to_file_path().unwrap()).unwrap();
        Mock::given(method("GET"))
            .and(path(format!("/{name}")))
            .and(authorized)
            .respond_with(ResponseTemplate::new(200).set_body_raw(bytes, "video/x-matroska"))
            .with_priority(1)
            .mount(&server)
            .await;
        let url = format!("{}/{name}", server.uri()).parse().unwrap();
        requests.push(LoadRequest::new(url, MediaKind::Video));
    }
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(401))
        .mount(&server)
        .await;
    let long = requests.pop().unwrap();
    let short = requests.pop().unwrap();
    (server, short, long)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_server_that_insists_on_the_header_gets_it() {
    let (server, _, long) = guarded_server().await;
    let mut rig = rig();

    rig.player.load(with_headers(long.clone())).unwrap();
    rig.loaded();
    let sent = headers_for(&server, "two-tracks.mkv").await;
    assert!(
        sent.iter()
            .all(|(authorization, _)| authorization.as_deref() == Some(AUTHORIZATION)),
        "{sent:?}"
    );

    // And without it, the file does not load.
    rig.player.load(long).unwrap();
    let events = rig.until("EndOfFile after the refused load", |event| {
        *event
            == PlayerEvent::EndOfFile {
                reason: EndReason::Error,
            }
    });
    assert!(
        events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );
}

/// mpv opens an appended file ahead of time, before that file's own options apply, so that
/// first request goes without the file's headers. This pins down that a server which refuses
/// it does not cost more than the gapless change: the file is opened again when its turn comes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn an_appended_file_behind_such_a_server_still_plays_when_its_turn_comes() {
    let (server, short, long) = guarded_server().await;
    let mut rig = rig();

    rig.player.load(with_headers(short)).unwrap();
    rig.loaded();
    rig.player.append(with_headers(long)).unwrap();
    let events = rig.until("the second Loaded", is_loaded);
    assert!(
        events.contains(&PlayerEvent::EndOfFile {
            reason: EndReason::Eof
        }),
        "{events:?}"
    );
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, PlayerEvent::Error(_))),
        "{events:?}"
    );

    let sent = headers_for(&server, "two-tracks.mkv").await;
    assert!(
        sent.iter()
            .any(|(authorization, _)| authorization.as_deref() == Some(AUTHORIZATION)),
        "{sent:?}"
    );
}

#[test]
fn a_header_that_cannot_be_passed_on_exactly_is_refused() {
    let mut rig = rig();
    for value in ["ends with a backslash\\", "two\r\nlines"] {
        let mut request = long();
        request.headers = vec![("X-Test".to_owned(), value.to_owned())];
        assert!(rig.player.load(request).is_err(), "{value:?}");
    }
    // Nothing was started.
    assert!(!rig.during(Duration::from_millis(300)).iter().any(is_loaded));
}

/// Everything logged during this test program, as (level, target, text).
static LOGGED: std::sync::Mutex<Vec<(log::Level, String, String)>> =
    std::sync::Mutex::new(Vec::new());

struct KeepLogs;

impl log::Log for KeepLogs {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }

    fn log(&self, record: &log::Record) {
        LOGGED.lock().unwrap().push((
            record.level(),
            record.target().to_owned(),
            record.args().to_string(),
        ));
    }

    fn flush(&self) {}
}

#[test]
fn what_mpv_complains_about_is_logged_without_the_query_of_the_address() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        log::set_logger(&KeepLogs).unwrap();
        log::set_max_level(log::LevelFilter::Trace);
    });

    let mut rig = rig();
    // Nothing listens on port 9. The query stands for the access token that the address of a
    // converted stream carries.
    let address = "http://127.0.0.1:9/videos/1/master.m3u8?ApiKey=SECRET-TOKEN&DeviceId=d";
    rig.player
        .load(LoadRequest::new(address.parse().unwrap(), MediaKind::Video))
        .unwrap();
    rig.until("EndOfFile", is_end);

    // The complaint may arrive a moment after the end.
    let deadline = Instant::now() + Duration::from_secs(3);
    let about_the_address = loop {
        let logged = LOGGED.lock().unwrap().clone();
        let found: Vec<_> = logged
            .into_iter()
            .filter(|(_, target, text)| target == "mpv" && text.contains("master.m3u8"))
            .collect();
        if !found.is_empty() || Instant::now() > deadline {
            break found;
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    assert!(
        !about_the_address.is_empty(),
        "nothing logged: {:?}",
        LOGGED.lock().unwrap()
    );
    for (level, _, text) in &about_the_address {
        assert!(*level <= log::Level::Warn);
        assert!(text.contains("master.m3u8?<redacted>"), "{text}");
    }
    let everything = LOGGED.lock().unwrap().clone();
    assert!(
        !everything
            .iter()
            .any(|(_, _, text)| text.contains("SECRET-TOKEN")),
        "{everything:?}"
    );
}
