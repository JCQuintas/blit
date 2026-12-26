//! Acceptance tests for the extensibility seams (PLAN.md §5.7): music and SyncPlay must be
//! additive, so these exercise an audio queue with no surface, a non-local authority that
//! schedules commands, and the rate and buffering paths SyncPlay depends on.
//!
//! The third test's second half, `set_rate` on the real mpv player, lives with `player-mpv`.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{MediaKind, QueueId, QueueItem};
use player::{
    AuthorityCtx, CommandSource, Disposition, EndReason, Instant, LoadRequest, LocalAuthority,
    PlaybackAuthority, PlaybackCommand, PlaybackSession, PlayerError, PlayerEvent, RepeatMode,
    SessionEvent, SourcePurpose, Status, SubMeta, Track, TrackId, TrackKind,
    fake::{Call, FakeHandle, FakePlayer, fake_url, settle},
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use url::Url;

struct Fixture {
    session: PlaybackSession,
    player: FakeHandle,
    ids: Vec<QueueId>,
    urls: Vec<Url>,
    now: Instant,
}

impl Fixture {
    /// A session with `count` audio items queued. Nothing is dispatched yet.
    fn new(count: usize, authority: Box<dyn PlaybackAuthority>) -> (Self, Vec<QueueItem>) {
        let (player, handle) = FakePlayer::with_handle();
        let items: Vec<QueueItem> = (0..count)
            .map(|n| {
                QueueItem::new(
                    format!("track-{n}").as_str(),
                    MediaKind::Audio,
                    format!("Track {n}"),
                )
            })
            .collect();
        let fixture = Self {
            session: PlaybackSession::new(Box::new(player), authority),
            player: handle,
            ids: items.iter().map(|item| item.queue_id).collect(),
            urls: items.iter().map(|item| fake_url(&item.item_id)).collect(),
            now: Instant::now(),
        };
        (fixture, items)
    }

    /// The same fixture, already playing its first item.
    fn playing(count: usize, authority: Box<dyn PlaybackAuthority>) -> Self {
        let (mut fixture, items) = Self::new(count, authority);
        fixture.press(PlaybackCommand::SetQueue { items, start: 0 });
        fixture
    }

    /// What a UI control does: one command through the session, then let everything settle.
    fn press(&mut self, command: PlaybackCommand) -> Vec<SessionEvent> {
        self.session
            .dispatch(command, CommandSource::LocalUi, self.now);
        self.settle()
    }

    fn settle(&mut self) -> Vec<SessionEvent> {
        settle(&mut self.session, &self.player, self.now)
    }

    /// Calls the player received after the first `mark`.
    fn calls_since(&self, mark: usize) -> Vec<Call> {
        self.player.calls().split_off(mark)
    }

    fn mark(&self) -> usize {
        self.player.calls().len()
    }

    fn finish_current(&mut self) {
        self.player.finish_current();
        self.settle();
    }

    fn current(&self) -> Option<QueueId> {
        self.session.state().current
    }

    fn append_of(&self, index: usize) -> Call {
        Call::Append(LoadRequest::new(self.urls[index].clone(), MediaKind::Audio))
    }
}

fn is_load(call: &Call) -> bool {
    matches!(call, Call::Load(_))
}

#[test]
fn an_audio_queue_plays_with_no_surface() {
    let mut f = Fixture::playing(3, Box::new(LocalAuthority));
    assert_eq!(f.session.state().status, Status::Loaded);
    assert_eq!(f.current(), Some(f.ids[0]));
    assert_eq!(f.player.loaded(), Some(f.urls[0].clone()));
    assert!(
        f.player.calls().contains(&f.append_of(1)),
        "the next item is handed over ahead of time"
    );

    // The first track ends. The player already holds the second, so nothing is loaded.
    let mark = f.mark();
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!(f.player.loaded(), Some(f.urls[1].clone()));
    assert_eq!(f.session.state().status, Status::Loaded);
    assert!(
        !f.calls_since(mark).iter().any(is_load),
        "a gapless change needs no load"
    );
    assert!(f.calls_since(mark).contains(&f.append_of(2)));

    // Next, by hand.
    f.press(PlaybackCommand::Next);
    assert_eq!(f.current(), Some(f.ids[2]));
    assert_eq!(f.player.loaded(), Some(f.urls[2].clone()));

    // Next at the end of the queue does nothing without repeat.
    let mark = f.mark();
    f.press(PlaybackCommand::Next);
    assert_eq!(f.current(), Some(f.ids[2]));
    assert!(f.calls_since(mark).is_empty());

    f.press(PlaybackCommand::Previous);
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!(f.player.loaded(), Some(f.urls[1].clone()));

    // Repeat all: the last track wraps around to the first when it ends.
    f.press(PlaybackCommand::PlayItem(f.ids[2]));
    f.press(PlaybackCommand::SetRepeat(RepeatMode::All));
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[0]));
    assert_eq!(f.player.loaded(), Some(f.urls[0].clone()));

    // Repeat one: the track that ends plays again.
    f.press(PlaybackCommand::SetRepeat(RepeatMode::One));
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[0]));
    assert_eq!(f.player.loaded(), Some(f.urls[0].clone()));
    assert_eq!(f.session.state().status, Status::Loaded);

    // Shuffle reorders the queue without interrupting the current track, and is reversible.
    f.press(PlaybackCommand::SetRepeat(RepeatMode::Off));
    let mark = f.mark();
    let reported = f.press(PlaybackCommand::Shuffle { seed: 3 });
    assert!(reported.contains(&SessionEvent::QueueChanged));
    assert!(f.session.queue().is_shuffled());
    assert_eq!(f.current(), Some(f.ids[0]));
    assert_eq!(f.session.queue().items()[0].queue_id, f.ids[0]);
    assert!(!f.calls_since(mark).iter().any(is_load));
    f.press(PlaybackCommand::Unshuffle);
    let order: Vec<QueueId> = f
        .session
        .queue()
        .items()
        .iter()
        .map(|item| item.queue_id)
        .collect();
    assert_eq!(order, f.ids);

    // The last track ends with nothing after it: playback stops.
    f.press(PlaybackCommand::PlayItem(f.ids[2]));
    f.finish_current();
    assert_eq!(f.session.state().status, Status::Idle);

    let touched_a_surface = f
        .player
        .calls()
        .iter()
        .any(|call| matches!(call, Call::AttachSurface(_) | Call::DetachSurface));
    assert!(
        !touched_a_surface,
        "audio playback must not need a video surface"
    );
}

/// Stands in for SyncPlay: a local intent is not applied. It comes back scheduled for a later
/// instant, as a server-timed command would.
struct Deferring {
    delay: Duration,
    seen: Arc<Mutex<Vec<(PlaybackCommand, CommandSource)>>>,
}

impl PlaybackAuthority for Deferring {
    fn handle(
        &mut self,
        command: &PlaybackCommand,
        source: CommandSource,
        ctx: &mut AuthorityCtx<'_>,
    ) -> Disposition {
        self.seen.lock().unwrap().push((command.clone(), source));
        ctx.schedule_at(ctx.now() + self.delay, command.clone());
        Disposition::Consumed
    }

    fn on_player_event(&mut self, _: &PlayerEvent, _: &mut AuthorityCtx<'_>) {}
}

#[test]
fn a_forwarding_authority_applies_commands_at_the_scheduled_instant() {
    let mut f = Fixture::playing(2, Box::new(LocalAuthority));
    let seen = Arc::new(Mutex::new(Vec::new()));
    let delay = Duration::from_millis(100);
    f.session.set_authority(Box::new(Deferring {
        delay,
        seen: seen.clone(),
    }));
    let (t0, mark) = (f.now, f.mark());

    // The caller does exactly what it did under the local authority.
    f.press(PlaybackCommand::Pause);
    assert_eq!(
        *seen.lock().unwrap(),
        [(PlaybackCommand::Pause, CommandSource::LocalUi)]
    );
    assert!(
        f.calls_since(mark).is_empty(),
        "nothing is applied when the command is dispatched"
    );
    assert!(!f.session.state().paused);
    assert_eq!(f.session.next_deadline(), Some(t0 + delay));

    // Not a moment early.
    assert_eq!(
        f.session.poll(t0 + delay - Duration::from_millis(1)),
        Some(t0 + delay)
    );
    assert!(f.calls_since(mark).is_empty());

    // At the instant.
    assert_eq!(f.session.poll(t0 + delay), None);
    f.settle();
    assert_eq!(f.calls_since(mark), [Call::SetPaused(true)]);
    assert!(f.session.state().paused);

    // Several pending commands run in time order, and only those that are due.
    let mark = f.mark();
    f.session.dispatch(
        PlaybackCommand::Play,
        CommandSource::MediaKeys,
        t0 + Duration::from_secs(1),
    );
    f.session.dispatch(
        PlaybackCommand::Seek(Duration::from_secs(30)),
        CommandSource::RemoteSession,
        t0 + Duration::from_millis(1010),
    );
    assert_eq!(
        f.session.poll(t0 + Duration::from_millis(1105)),
        Some(t0 + Duration::from_millis(1110))
    );
    assert_eq!(f.calls_since(mark), [Call::SetPaused(false)]);
    assert_eq!(f.session.poll(t0 + Duration::from_secs(5)), None);
    assert_eq!(
        f.calls_since(mark),
        [Call::SetPaused(false), Call::Seek(Duration::from_secs(30))]
    );
    assert_eq!(
        seen.lock().unwrap().len(),
        3,
        "scheduled commands do not come back to the authority"
    );
}

/// Applies everything and remembers the player events it was shown, which is where SyncPlay
/// would report buffering to its group.
struct Observing {
    events: Arc<Mutex<Vec<PlayerEvent>>>,
}

impl PlaybackAuthority for Observing {
    fn handle(
        &mut self,
        _: &PlaybackCommand,
        _: CommandSource,
        _: &mut AuthorityCtx<'_>,
    ) -> Disposition {
        Disposition::Apply
    }

    fn on_player_event(&mut self, event: &PlayerEvent, _: &mut AuthorityCtx<'_>) {
        self.events.lock().unwrap().push(event.clone());
    }
}

#[test]
fn rate_and_buffering_flow_end_to_end() {
    let events = Arc::new(Mutex::new(Vec::new()));
    let mut f = Fixture::playing(
        1,
        Box::new(Observing {
            events: events.clone(),
        }),
    );

    // Rate: command -> authority -> player, and it shows in the state.
    let mark = f.mark();
    let reported = f.press(PlaybackCommand::SetRate(1.05));
    assert_eq!(f.calls_since(mark), [Call::SetRate(1.05)]);
    assert_eq!(f.session.state().rate, 1.05);
    assert!(reported.contains(&SessionEvent::StateChanged));

    // The player really runs at that rate, and positions arrive with their sampling instant.
    let sampled = f.now + Duration::from_secs(10);
    f.player.advance_time(Duration::from_secs(10), sampled);
    let reported = f.settle();
    assert_eq!(f.session.state().position, Duration::from_millis(10_500));
    assert_eq!(f.session.state().position_at, Some(sampled));
    assert_eq!(reported, [SessionEvent::PositionChanged]);

    // Buffering: player -> authority hook -> state.
    f.player.emit(PlayerEvent::Buffering(true));
    let reported = f.settle();
    assert!(f.session.state().buffering);
    assert_eq!(reported, [SessionEvent::StateChanged]);
    f.player.emit(PlayerEvent::Buffering(false));
    f.settle();
    assert!(!f.session.state().buffering);
    let buffering: Vec<PlayerEvent> = events
        .lock()
        .unwrap()
        .iter()
        .filter(|event| matches!(event, PlayerEvent::Buffering(_)))
        .cloned()
        .collect();
    assert_eq!(
        buffering,
        [PlayerEvent::Buffering(true), PlayerEvent::Buffering(false)]
    );
}

struct Refusing;

impl PlaybackAuthority for Refusing {
    fn handle(
        &mut self,
        _: &PlaybackCommand,
        _: CommandSource,
        _: &mut AuthorityCtx<'_>,
    ) -> Disposition {
        Disposition::Rejected("not allowed here")
    }

    fn on_player_event(&mut self, _: &PlayerEvent, _: &mut AuthorityCtx<'_>) {}
}

#[test]
fn a_rejected_command_is_reported_and_not_applied() {
    let mut f = Fixture::playing(1, Box::new(LocalAuthority));
    f.session.set_authority(Box::new(Refusing));
    let mark = f.mark();
    let reported = f.press(PlaybackCommand::Pause);
    assert!(f.calls_since(mark).is_empty());
    assert_eq!(
        reported,
        [SessionEvent::CommandRejected {
            command: PlaybackCommand::Pause,
            reason: "not allowed here"
        }]
    );
}

#[test]
fn a_source_that_arrives_for_a_skipped_item_is_ignored() {
    let (mut f, items) = Fixture::new(2, Box::new(LocalAuthority));
    // Drive by hand, so the first item's source is still outstanding when the user skips it.
    f.session.dispatch(
        PlaybackCommand::SetQueue { items, start: 0 },
        CommandSource::LocalUi,
        f.now,
    );
    f.session
        .dispatch(PlaybackCommand::Next, CommandSource::LocalUi, f.now);
    let wanted: Vec<(QueueId, SourcePurpose)> = f
        .session
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            SessionEvent::SourceNeeded {
                queue_id, purpose, ..
            } => Some((queue_id, purpose)),
            _ => None,
        })
        .collect();
    assert_eq!(
        wanted,
        [
            (f.ids[0], SourcePurpose::Play),
            (f.ids[1], SourcePurpose::Play)
        ]
    );

    f.session.provide_source(
        f.ids[0],
        LoadRequest::new(f.urls[0].clone(), MediaKind::Audio),
    );
    assert!(
        f.player.calls().is_empty(),
        "the skipped item must not start"
    );
    f.session.provide_source(
        f.ids[1],
        LoadRequest::new(f.urls[1].clone(), MediaKind::Audio),
    );
    f.settle();
    assert_eq!(f.player.loaded(), Some(f.urls[1].clone()));
    assert_eq!(f.current(), Some(f.ids[1]));
}

#[test]
fn stop_goes_idle_and_play_starts_the_current_item_again() {
    let mut f = Fixture::playing(2, Box::new(LocalAuthority));
    f.press(PlaybackCommand::Stop);
    assert_eq!(f.session.state().status, Status::Idle);
    assert_eq!(f.player.loaded(), None);

    f.press(PlaybackCommand::Play);
    assert_eq!(f.session.state().status, Status::Loaded);
    assert_eq!(f.player.loaded(), Some(f.urls[0].clone()));
}

#[test]
fn removing_the_current_item_moves_on_and_removing_the_last_stops() {
    let mut f = Fixture::playing(2, Box::new(LocalAuthority));
    f.press(PlaybackCommand::Remove(f.ids[0]));
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!(f.player.loaded(), Some(f.urls[1].clone()));

    f.press(PlaybackCommand::Remove(f.ids[1]));
    assert_eq!(f.session.state().status, Status::Idle);
    assert_eq!(f.player.loaded(), None);
    assert!(f.session.queue().is_empty());
}

#[test]
fn an_item_handed_over_ahead_of_time_is_taken_back_when_it_stops_being_next() {
    let mut f = Fixture::playing(3, Box::new(LocalAuthority));
    assert!(f.player.calls().contains(&f.append_of(1)));

    // The second track leaves the queue. The player must not go on to it by itself, and gets
    // the track that is next now.
    let (mark, second) = (f.mark(), f.ids[1]);
    f.press(PlaybackCommand::Remove(second));
    assert_eq!(f.calls_since(mark), [Call::ClearAppended, f.append_of(2)]);

    let mark = f.mark();
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[2]));
    assert_eq!(f.player.loaded(), Some(f.urls[2].clone()));
    assert!(!f.calls_since(mark).iter().any(is_load), "still gapless");

    // The same when nothing follows any more: the player is left holding nothing, so the end
    // of the item is simply the end.
    let mut f = Fixture::playing(2, Box::new(LocalAuthority));
    let (mark, second) = (f.mark(), f.ids[1]);
    f.press(PlaybackCommand::Remove(second));
    assert_eq!(f.calls_since(mark), [Call::ClearAppended]);
    let mark = f.mark();
    f.finish_current();
    assert_eq!(f.session.state().status, Status::Idle);
    assert_eq!(f.player.loaded(), None);
    assert!(f.calls_since(mark).is_empty());
}

#[test]
fn what_plays_stays_at_its_end_where_nothing_goes_on_by_itself() {
    let mut f = Fixture::playing(2, Box::new(LocalAuthority));
    assert!(f.player.calls().contains(&f.append_of(1)));

    // Said while the next is with the player already: it is taken back.
    let mark = f.mark();
    f.session.set_waits(true);
    assert_eq!(f.calls_since(mark), [Call::ClearAppended]);

    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[0]));
    assert_eq!(f.session.state().status, Status::Loaded);

    // Asked for, the next plays.
    f.press(PlaybackCommand::Next);
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!(f.player.loaded(), Some(f.urls[1].clone()));

    // The last of them ends as it ever did.
    f.finish_current();
    assert_eq!(f.session.state().status, Status::Idle);
}

#[test]
fn subtitle_files_are_added_to_an_item_once_the_player_has_it_open() {
    let (mut f, items) = Fixture::new(2, Box::new(LocalAuthority));
    let with_subtitles = |f: &Fixture, index: usize| {
        let mut request = LoadRequest::new(f.urls[index].clone(), MediaKind::Audio);
        let file = Url::parse(&format!("fake://subtitles/{index}.srt")).unwrap();
        request.external_subtitles = vec![(file.clone(), SubMeta::default())];
        (request, Call::AddExternalSubtitle(file))
    };
    let added = |f: &Fixture, call: &Call| f.player.calls().iter().filter(|c| *c == call).count();
    // By hand, to answer each request for a source with subtitles of the item's own.
    f.session.dispatch(
        PlaybackCommand::SetQueue { items, start: 0 },
        CommandSource::LocalUi,
        f.now,
    );
    f.session.take_events();
    let (first, first_added) = with_subtitles(&f, 0);
    f.session.provide_source(f.ids[0], first);
    // The player is given the file without them, and they wait until it has it open.
    assert_eq!(
        f.player.calls(),
        [Call::Load(LoadRequest::new(
            f.urls[0].clone(),
            MediaKind::Audio
        ))]
    );
    for event in f.player.take_events() {
        f.session.handle_player_event(event, f.now);
    }
    assert_eq!(added(&f, &first_added), 1);

    // The next item is handed over ahead of time; its subtitles are not, yet.
    f.session.take_events();
    let (second, second_added) = with_subtitles(&f, 1);
    f.session.provide_source(f.ids[1], second);
    assert!(f.player.calls().contains(&f.append_of(1)));
    assert_eq!(added(&f, &second_added), 0);
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!((added(&f, &first_added), added(&f, &second_added)), (1, 1));
}

#[test]
fn an_item_that_cannot_be_loaded_ends_in_idle_with_the_error_reported() {
    let (mut f, items) = Fixture::new(1, Box::new(LocalAuthority));
    f.session.dispatch(
        PlaybackCommand::SetQueue { items, start: 0 },
        CommandSource::LocalUi,
        f.now,
    );
    let asked = f.session.take_events();
    let queue_id = asked
        .iter()
        .find_map(|event| match event {
            SessionEvent::SourceNeeded { queue_id, .. } => Some(*queue_id),
            _ => None,
        })
        .unwrap();
    f.session.provide_source(
        queue_id,
        LoadRequest::new(f.urls[0].clone(), MediaKind::Audio),
    );
    assert_eq!(f.session.state().status, Status::Loading);

    // A real player that cannot open the file says so and ends it, with no `Loaded` before.
    f.player.take_events();
    let error = PlayerError("unrecognized file format".to_owned());
    f.session
        .handle_player_event(PlayerEvent::Error(error.clone()), f.now);
    f.session.handle_player_event(
        PlayerEvent::EndOfFile {
            reason: EndReason::Error,
        },
        f.now,
    );

    assert_eq!(f.session.state().status, Status::Idle);
    assert!(
        f.session
            .take_events()
            .contains(&SessionEvent::PlayerError(error))
    );
}

#[test]
fn an_item_that_starts_in_the_middle_is_there_from_the_first_moment() {
    let (mut f, items) = Fixture::new(1, Box::new(LocalAuthority));
    f.session.dispatch(
        PlaybackCommand::SetQueue { items, start: 0 },
        CommandSource::LocalUi,
        f.now,
    );
    let asked = f.session.take_events();
    let queue_id = asked
        .iter()
        .find_map(|event| match event {
            SessionEvent::SourceNeeded { queue_id, .. } => Some(*queue_id),
            _ => None,
        })
        .unwrap();
    let mut request = LoadRequest::new(f.urls[0].clone(), MediaKind::Audio);
    request.start = Duration::from_secs(90);
    f.session.provide_source(queue_id, request);

    // The player has said nothing yet. Whatever is told to a server now must not be "at the
    // beginning": that would throw away the place the user had got to.
    assert_eq!(f.session.state().position, Duration::from_secs(90));
    f.settle();
    assert_eq!(f.session.state().status, Status::Loaded);
    assert_eq!(f.session.state().position, Duration::from_secs(90));
}

#[test]
fn a_track_is_chosen_before_the_player_says_so() {
    let mut f = Fixture::playing(1, Box::new(LocalAuthority));
    let subtitles = |on: Option<i64>| -> Vec<Track> {
        [1, 2]
            .into_iter()
            .map(|id| Track {
                id: TrackId(id),
                kind: TrackKind::Subtitle,
                title: None,
                language: None,
                codec: None,
                notes: Default::default(),
                selected: on == Some(id),
            })
            .collect()
    };
    let choose = |f: &mut Fixture, id: Option<i64>| {
        f.press(PlaybackCommand::SelectTrack(
            TrackKind::Subtitle,
            id.map(TrackId),
        ));
    };
    f.player
        .emit(PlayerEvent::TracksChanged(subtitles(Some(1))));
    f.settle();

    // The fake player never answers a choice: what is on is what was asked for.
    choose(&mut f, Some(2));
    assert_eq!(f.session.state().tracks, subtitles(Some(2)));
    choose(&mut f, None);
    assert_eq!(f.session.state().tracks, subtitles(None));
    // A track that is not there is passed on all the same, and nothing is assumed about it.
    choose(&mut f, Some(7));
    assert_eq!(f.session.state().tracks, subtitles(None));
    // And the player has the last word.
    f.player
        .emit(PlayerEvent::TracksChanged(subtitles(Some(1))));
    f.settle();
    assert_eq!(f.session.state().tracks, subtitles(Some(1)));
}

#[test]
fn what_was_chosen_by_hand_is_chosen_again_in_what_follows_by_language() {
    let mut f = Fixture::playing(3, Box::new(LocalAuthority));
    let track = |kind, id, language: &str, selected| Track {
        id: TrackId(id),
        kind,
        title: None,
        language: Some(language.to_owned()),
        codec: None,
        notes: Default::default(),
        selected,
    };
    // What a player says of a file once it is open: English audio on and no subtitles.
    // In `swapped` the languages are the other way around.
    let opened = |f: &mut Fixture, swapped: bool| {
        let (first, second) = if swapped {
            ("por", "eng")
        } else {
            ("eng", "por")
        };
        let tracks = vec![
            track(TrackKind::Audio, 1, first, true),
            track(TrackKind::Audio, 2, second, false),
            track(TrackKind::Subtitle, 1, first, false),
            track(TrackKind::Subtitle, 2, second, false),
        ];
        f.player.emit(PlayerEvent::Loaded {
            duration: Some(Duration::from_secs(60)),
            tracks,
        });
        let mark = f.mark();
        f.settle();
        f.calls_since(mark)
    };
    let on = |f: &Fixture, kind| -> Option<i64> {
        let tracks = &f.session.state().tracks;
        let on = tracks.iter().find(|t| t.kind == kind && t.selected);
        on.map(|track| track.id.0)
    };

    // Nothing chosen yet: the file is left as the player opened it.
    assert_eq!(opened(&mut f, false), []);
    f.press(PlaybackCommand::SelectTrack(
        TrackKind::Audio,
        Some(TrackId(2)),
    ));
    f.press(PlaybackCommand::SelectTrack(
        TrackKind::Subtitle,
        Some(TrackId(2)),
    ));

    // The next file has them in another order: Portuguese is asked for where it is there.
    f.finish_current();
    assert_eq!(f.current(), Some(f.ids[1]));
    assert_eq!(
        opened(&mut f, true),
        [Call::SelectTrack(TrackKind::Subtitle, Some(TrackId(1)))]
    );
    assert_eq!(
        (on(&f, TrackKind::Audio), on(&f, TrackKind::Subtitle)),
        (Some(1), Some(1))
    );

    // Subtitles off by hand: off in the next one too, where the player would have some on.
    f.press(PlaybackCommand::SelectTrack(TrackKind::Subtitle, None));
    f.finish_current();
    let mark = f.mark();
    f.player.emit(PlayerEvent::Loaded {
        duration: None,
        tracks: vec![
            track(TrackKind::Audio, 1, "por", true),
            track(TrackKind::Subtitle, 1, "eng", true),
        ],
    });
    f.settle();
    assert_eq!(
        f.calls_since(mark),
        [Call::SelectTrack(TrackKind::Subtitle, None)]
    );

    // Portuguese by hand again, and the file opened anew: Portuguese again.
    assert_eq!(opened(&mut f, true), []);
    let portuguese = PlaybackCommand::SelectTrack(TrackKind::Subtitle, Some(TrackId(1)));
    f.press(portuguese.clone());
    assert_eq!(
        opened(&mut f, true),
        [Call::SelectTrack(TrackKind::Subtitle, Some(TrackId(1)))]
    );
    // Then something by hand that is no track of the player's, as subtitles are that a
    // source draws into the picture: French, which this file has no track in. Portuguese
    // is not gone back to beside it.
    f.session.wish(TrackKind::Subtitle, Some("fra".to_owned()));
    assert_eq!(opened(&mut f, true), []);
    // The like without a language: nothing is wished, and nothing gone back to.
    f.press(portuguese);
    f.session.wish(TrackKind::Subtitle, None);
    assert_eq!(opened(&mut f, true), []);

    // Other things to play: nothing is wished any more.
    let (_, items) = Fixture::new(1, Box::new(LocalAuthority));
    f.press(PlaybackCommand::SetQueue { items, start: 0 });
    assert_eq!(opened(&mut f, false), []);
}

#[test]
fn a_seek_is_where_playback_is_before_the_player_says_so() {
    let mut f = Fixture::playing(1, Box::new(LocalAuthority));
    let mark = f.mark();
    let now = f.now;
    let step = |f: &mut Fixture| {
        let target = f.session.state().position + Duration::from_secs(10);
        f.session
            .dispatch(PlaybackCommand::Seek(target), CommandSource::LocalUi, now);
    };

    // Two steps before the player has answered the first.
    step(&mut f);
    assert!(
        f.session
            .take_events()
            .contains(&SessionEvent::PositionChanged)
    );
    step(&mut f);

    assert_eq!(f.session.state().position, Duration::from_secs(20));
    // Nobody sampled that position; nothing may be extrapolated from it.
    assert_eq!(f.session.state().position_at, None);
    assert_eq!(
        f.calls_since(mark),
        [
            Call::Seek(Duration::from_secs(10)),
            Call::Seek(Duration::from_secs(20))
        ]
    );
    f.settle();
    assert_eq!(f.session.state().position, Duration::from_secs(20));
}
