//! A scriptable [`Player`] for tests, here and in the crates above this one.
//!
//! It records every call, answers commands with the events a real player would send, and lets
//! a test inject the rest (buffering, end of file, time passing) through its [`FakeHandle`].

use crate::{
    player::{
        EndReason, LoadRequest, Player, PlayerEvent, PlayerSnapshot, Result, SeekTarget, SubMeta,
        TrackId, TrackKind, VideoSurface,
    },
    session::{PlaybackSession, SessionEvent},
};
use domain::{ItemId, PlayerCapabilities};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use url::Url;
use web_time::Instant;

/// What was asked of the player, in order.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    Load(LoadRequest),
    Append(LoadRequest),
    ClearAppended,
    SetPaused(bool),
    Seek(Duration),
    SetRate(f64),
    SetVolume(f32),
    SetMuted(bool),
    SetPassthrough(bool),
    SelectTrack(TrackKind, Option<TrackId>),
    AddExternalSubtitle(Url),
    AttachSurface(VideoSurface),
    DetachSurface,
    Stop,
}

/// Every fake item is this long.
pub const FAKE_DURATION: Duration = Duration::from_secs(180);

struct Shared {
    calls: Vec<Call>,
    events: VecDeque<PlayerEvent>,
    loaded: Option<LoadRequest>,
    appended: Option<LoadRequest>,
    position: Duration,
    sampled_at: Instant,
    paused: bool,
    rate: f64,
    covered_bottom: f32,
    subtitle_scale: f32,
    subtitle_look: crate::SubtitleLook,
    can_pass_through: bool,
}

impl Shared {
    fn start(&mut self, request: LoadRequest) {
        self.position = request.start;
        self.loaded = Some(request);
        self.events.push_back(PlayerEvent::Loaded {
            duration: Some(FAKE_DURATION),
            tracks: Vec::new(),
        });
    }
}

fn lock(shared: &Mutex<Shared>) -> MutexGuard<'_, Shared> {
    // A test that panicked while holding the lock has already failed; keep going.
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

pub struct FakePlayer {
    shared: Arc<Mutex<Shared>>,
}

/// The test's side of a [`FakePlayer`] that has been handed to a session.
#[derive(Clone)]
pub struct FakeHandle {
    shared: Arc<Mutex<Shared>>,
}

impl FakePlayer {
    pub fn with_handle() -> (Self, FakeHandle) {
        let shared = Arc::new(Mutex::new(Shared {
            calls: Vec::new(),
            events: VecDeque::new(),
            loaded: None,
            appended: None,
            position: Duration::ZERO,
            sampled_at: Instant::now(),
            paused: false,
            rate: 1.,
            covered_bottom: 0.,
            subtitle_scale: 1.,
            subtitle_look: crate::SubtitleLook::default(),
            can_pass_through: false,
        }));
        (
            Self {
                shared: shared.clone(),
            },
            FakeHandle { shared },
        )
    }

    fn note(&self, call: Call) {
        lock(&self.shared).calls.push(call);
    }

    /// Records a call and keeps the lock, for calls that also change the fake's state.
    fn record(&self, call: Call) -> MutexGuard<'_, Shared> {
        let mut shared = lock(&self.shared);
        shared.calls.push(call);
        shared
    }
}

impl Player for FakePlayer {
    fn load(&mut self, request: LoadRequest) -> Result<()> {
        let mut shared = self.record(Call::Load(request.clone()));
        shared.appended = None;
        if shared.loaded.is_some() {
            shared.events.push_back(PlayerEvent::EndOfFile {
                reason: EndReason::Stopped,
            });
        }
        shared.start(request);
        Ok(())
    }

    fn append(&mut self, request: LoadRequest) -> Result<()> {
        let mut shared = self.record(Call::Append(request.clone()));
        shared.appended = Some(request);
        Ok(())
    }

    fn clear_appended(&mut self) {
        self.record(Call::ClearAppended).appended = None;
    }

    fn set_paused(&mut self, paused: bool) {
        let mut shared = self.record(Call::SetPaused(paused));
        shared.paused = paused;
        shared.events.push_back(PlayerEvent::Paused(paused));
    }

    fn seek(&mut self, target: SeekTarget) {
        let mut shared = self.record(Call::Seek(target.0));
        shared.position = target.0;
        let at = shared.sampled_at;
        shared.events.push_back(PlayerEvent::Seeked);
        shared
            .events
            .push_back(PlayerEvent::PositionChanged { pos: target.0, at });
    }

    fn set_rate(&mut self, rate: f64) {
        self.record(Call::SetRate(rate)).rate = rate;
    }

    fn set_volume(&mut self, volume: f32) {
        self.note(Call::SetVolume(volume));
    }

    fn set_muted(&mut self, muted: bool) {
        self.note(Call::SetMuted(muted));
    }

    fn can_pass_through(&self) -> bool {
        lock(&self.shared).can_pass_through
    }

    fn set_passthrough(&mut self, on: bool) {
        self.note(Call::SetPassthrough(on));
    }

    fn select_track(&mut self, kind: TrackKind, id: Option<TrackId>) {
        self.note(Call::SelectTrack(kind, id));
    }

    fn add_external_subtitle(&mut self, url: Url, _: SubMeta) {
        self.note(Call::AddExternalSubtitle(url));
    }

    /// Kept, not noted among the calls: it follows what is drawn, not what anyone asked for.
    fn set_covered_bottom(&mut self, fraction: f32) {
        lock(&self.shared).covered_bottom = fraction;
    }

    /// Kept likewise.
    fn set_subtitle_scale(&mut self, times: f32) {
        lock(&self.shared).subtitle_scale = times;
    }

    /// And this.
    fn set_subtitle_look(&mut self, look: crate::SubtitleLook) {
        lock(&self.shared).subtitle_look = look;
    }

    fn attach_surface(&mut self, surface: VideoSurface) -> Result<()> {
        self.note(Call::AttachSurface(surface));
        Ok(())
    }

    fn detach_surface(&mut self) {
        self.note(Call::DetachSurface);
    }

    fn stop(&mut self) {
        let mut shared = self.record(Call::Stop);
        shared.appended = None;
        if shared.loaded.take().is_some() {
            shared.events.push_back(PlayerEvent::EndOfFile {
                reason: EndReason::Stopped,
            });
        }
    }

    fn snapshot(&self) -> PlayerSnapshot {
        let shared = lock(&self.shared);
        PlayerSnapshot {
            position: shared.position,
            at: shared.sampled_at,
            paused: shared.paused,
            rate: shared.rate,
        }
    }

    /// Nothing: a test that negotiates playback brings its own.
    fn capabilities(&self) -> PlayerCapabilities {
        PlayerCapabilities::default()
    }
}

impl FakeHandle {
    /// From here on the player says it can hand sound on undecoded.
    pub fn let_pass_through(&self) {
        lock(&self.shared).can_pass_through = true;
    }

    /// What the player was last told about how much of the picture's bottom is covered.
    pub fn covered_bottom(&self) -> f32 {
        lock(&self.shared).covered_bottom
    }

    /// How big the player was last told to draw subtitles, in times its own size.
    pub fn subtitle_scale(&self) -> f32 {
        lock(&self.shared).subtitle_scale
    }

    /// How the player was last told subtitles are to look.
    pub fn subtitle_look(&self) -> crate::SubtitleLook {
        lock(&self.shared).subtitle_look
    }

    pub fn calls(&self) -> Vec<Call> {
        lock(&self.shared).calls.clone()
    }

    /// Forgets the calls recorded so far, so a test can look at one step in isolation.
    pub fn clear_calls(&self) {
        lock(&self.shared).calls.clear();
    }

    /// The URL of the item the player is on.
    pub fn loaded(&self) -> Option<Url> {
        lock(&self.shared)
            .loaded
            .as_ref()
            .map(|request| request.url.clone())
    }

    pub fn take_events(&self) -> Vec<PlayerEvent> {
        lock(&self.shared).events.drain(..).collect()
    }

    /// Queues an event as if the player had sent it, e.g. `Buffering(true)`.
    pub fn emit(&self, event: PlayerEvent) {
        lock(&self.shared).events.push_back(event);
    }

    /// Plays for `elapsed` of wall time and reports the new position, sampled at `at`.
    pub fn advance_time(&self, elapsed: Duration, at: Instant) {
        let mut shared = lock(&self.shared);
        if shared.paused || shared.loaded.is_none() {
            return;
        }
        let rate = shared.rate;
        shared.position += elapsed.mul_f64(rate);
        shared.sampled_at = at;
        let pos = shared.position;
        shared
            .events
            .push_back(PlayerEvent::PositionChanged { pos, at });
    }

    /// The current item reaches its end. An appended item starts by itself, as with a real
    /// gapless player.
    pub fn finish_current(&self) {
        let mut shared = lock(&self.shared);
        if shared.loaded.take().is_none() {
            return;
        }
        shared.events.push_back(PlayerEvent::EndOfFile {
            reason: EndReason::Eof,
        });
        if let Some(next) = shared.appended.take() {
            shared.start(next);
        }
    }
}

/// The URL [`settle`] gives the player for an item.
#[expect(
    clippy::expect_used,
    reason = "the base is a constant and the id goes in as one escaped path segment"
)]
pub fn fake_url(item_id: &ItemId) -> Url {
    let mut url = Url::parse("fake://item/").expect("constant URL");
    url.path_segments_mut()
        .expect("the constant URL has a path")
        .push(&item_id.0);
    url
}

/// Plays the driver's part until nothing more happens: forwards the fake's events to the
/// session and answers every source request with [`fake_url`]. Returns what the session
/// reported, source requests included.
pub fn settle(
    session: &mut PlaybackSession,
    handle: &FakeHandle,
    now: Instant,
) -> Vec<SessionEvent> {
    let mut reported = Vec::new();
    loop {
        let player_events = handle.take_events();
        let session_events = {
            for event in player_events.iter().cloned() {
                session.handle_player_event(event, now);
            }
            session.take_events()
        };
        if player_events.is_empty() && session_events.is_empty() {
            return reported;
        }
        for event in session_events {
            if let SessionEvent::SourceNeeded {
                queue_id, item_id, ..
            } = &event
            {
                let kind = session
                    .queue()
                    .items()
                    .iter()
                    .find(|item| item.queue_id == *queue_id)
                    .map(|item| item.kind);
                if let Some(kind) = kind {
                    session.provide_source(*queue_id, LoadRequest::new(fake_url(item_id), kind));
                }
            }
            reported.push(event);
        }
    }
}
