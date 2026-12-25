//! The command bus vocabulary and the playback authority seam (PLAN.md §5.2).
//!
//! Every playback mutation is a [`PlaybackCommand`]. An authority decides what happens to it:
//! apply it now, take it over (forward it, schedule it), or reject it. Local playback applies
//! everything; SyncPlay will forward local intents to the server and apply only what the server
//! schedules, without the UI or any player changing.

use crate::{
    group::GroupAct,
    player::{PlayerEvent, TrackId, TrackKind},
    queue::RepeatMode,
    session::PlaybackState,
};
use domain::{QueueId, QueueItem};
use std::time::Duration;
use web_time::Instant;

/// Where a command came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandSource {
    LocalUi,
    MediaKeys,
    RemoteSession,
    SyncPlay,
}

#[derive(Clone, Debug, PartialEq)]
pub enum PlaybackCommand {
    Play,
    Pause,
    TogglePause,
    Seek(Duration),
    Next,
    Previous,
    Stop,
    SetRate(f64),
    SetVolume(f32),
    SetMuted(bool),
    SelectTrack(TrackKind, Option<TrackId>),
    /// Replace the queue and start playing at index `start`.
    SetQueue {
        items: Vec<QueueItem>,
        start: usize,
    },
    /// Play an item that is already in the queue.
    PlayItem(QueueId),
    /// Add an item right after the current one (`next`) or at the end.
    Enqueue {
        item: QueueItem,
        next: bool,
    },
    Remove(QueueId),
    Move {
        id: QueueId,
        to: usize,
    },
    /// What there is to play is these from here on, in this order, and what plays plays
    /// on at its place among them: nothing where it is not among them. A group's queue
    /// comes so when something is added to it or its order changes.
    Requeue {
        items: Vec<QueueItem>,
    },
    SetRepeat(RepeatMode),
    /// Shuffle the queue with this seed; the current item keeps playing.
    Shuffle {
        seed: u64,
    },
    Unshuffle,
    /// What a group has all its members do (docs/decisions/0071): at `at`, be at `position`
    /// in `entry`, and from then on play or not. Only the authority of somebody in a group
    /// makes anything of it.
    Group {
        act: GroupAct,
        /// None for what is about nothing in particular, as stopping is.
        entry: Option<QueueId>,
        position: Duration,
        at: Instant,
    },
}

/// What an authority decided about a command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    /// Apply the command now, as given.
    Apply,
    /// The authority took the command over (forwarded or scheduled it). Nothing is applied now.
    Consumed,
    Rejected(&'static str),
}

/// What an authority can see and do while it handles a command or a player event.
pub struct AuthorityCtx<'a> {
    now: Instant,
    state: &'a PlaybackState,
    pub(crate) scheduled: Vec<(Instant, PlaybackCommand)>,
    pub(crate) immediate: Vec<PlaybackCommand>,
    pub(crate) cancel: bool,
    pub(crate) wake: Option<Instant>,
}

impl<'a> AuthorityCtx<'a> {
    pub(crate) fn new(now: Instant, state: &'a PlaybackState) -> Self {
        Self {
            now,
            state,
            scheduled: Vec::new(),
            immediate: Vec::new(),
            cancel: false,
            wake: None,
        }
    }

    pub fn now(&self) -> Instant {
        self.now
    }

    pub fn state(&self) -> &PlaybackState {
        self.state
    }

    /// Applies `command` when the clock reaches `at`, without consulting the authority again.
    /// A time in the past means the next [`poll`](crate::PlaybackSession::poll).
    pub fn schedule_at(&mut self, at: Instant, command: PlaybackCommand) {
        self.scheduled.push((at, command));
    }

    /// Applies `command` as soon as the authority returns, without consulting it again.
    pub fn apply(&mut self, command: PlaybackCommand) {
        self.immediate.push(command);
    }

    /// Takes back everything that was put off until a moment and has not been done yet.
    pub fn cancel_scheduled(&mut self) {
        self.scheduled.clear();
        self.cancel = true;
    }

    /// Has the authority looked in on again when the clock reaches `at`
    /// ([`PlaybackAuthority::on_wake`]). One moment is kept: the last one asked for.
    pub fn wake_at(&mut self, at: Instant) {
        self.wake = Some(at);
    }
}

pub trait PlaybackAuthority: Send {
    /// Decides what happens to a command.
    fn handle(
        &mut self,
        command: &PlaybackCommand,
        source: CommandSource,
        ctx: &mut AuthorityCtx<'_>,
    ) -> Disposition;

    /// Sees every player event before the session acts on it, e.g. to report buffering to a group.
    fn on_player_event(&mut self, event: &PlayerEvent, ctx: &mut AuthorityCtx<'_>);

    /// The moment asked for with [`AuthorityCtx::wake_at`] has come.
    fn on_wake(&mut self, _: &mut AuthorityCtx<'_>) {}

    /// Whether the queue goes on by itself when an item ends. Where not, the authority says
    /// what plays next, and the next item is not handed to the player ahead of time.
    fn advances(&self) -> bool {
        true
    }
}

/// Plain local playback: every command applies immediately.
#[derive(Clone, Copy, Debug, Default)]
pub struct LocalAuthority;

impl PlaybackAuthority for LocalAuthority {
    fn handle(
        &mut self,
        _: &PlaybackCommand,
        _: CommandSource,
        _: &mut AuthorityCtx<'_>,
    ) -> Disposition {
        Disposition::Apply
    }

    fn on_player_event(&mut self, _: &PlayerEvent, _: &mut AuthorityCtx<'_>) {}
}
