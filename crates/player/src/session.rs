//! The playback session: queue, player and authority behind one command entry point
//! (PLAN.md §5.1, §5.2). It lives at app level and outlives any view.
//!
//! The session never waits and never reads a clock. Its driver:
//! - calls [`PlaybackSession::dispatch`] for every command, from any source;
//! - forwards the player's events to [`PlaybackSession::handle_player_event`];
//! - calls [`PlaybackSession::poll`] when the deadline it last returned is reached;
//! - drains [`PlaybackSession::take_events`], resolving each [`SessionEvent::SourceNeeded`] into
//!   a [`LoadRequest`] and answering with [`PlaybackSession::provide_source`].

use crate::{
    authority::{AuthorityCtx, CommandSource, Disposition, PlaybackAuthority, PlaybackCommand},
    player::{
        EndReason, LoadRequest, Player, PlayerError, PlayerEvent, SeekTarget, SubMeta, Track,
    },
    queue::{Advance, Queue},
};
use domain::{ItemId, QueueId};
use std::{collections::HashMap, time::Duration};
use url::Url;
use web_time::Instant;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Status {
    /// Nothing is loaded.
    #[default]
    Idle,
    /// An item was chosen and the player has not reported it loaded yet.
    Loading,
    /// The player has the current item.
    Loaded,
}

/// What the rest of the app may know about playback. UI state is a projection of this.
#[derive(Clone, Debug, PartialEq)]
pub struct PlaybackState {
    pub status: Status,
    pub current: Option<QueueId>,
    pub paused: bool,
    pub buffering: bool,
    pub position: Duration,
    /// When `position` was sampled by the player.
    pub position_at: Option<Instant>,
    pub duration: Option<Duration>,
    pub rate: f64,
    pub volume: f32,
    pub muted: bool,
    pub tracks: Vec<Track>,
}

impl Default for PlaybackState {
    fn default() -> Self {
        Self {
            status: Status::Idle,
            current: None,
            paused: false,
            buffering: false,
            position: Duration::ZERO,
            position_at: None,
            duration: None,
            rate: 1.,
            volume: 1.,
            muted: false,
            tracks: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourcePurpose {
    /// The item should start playing.
    Play,
    /// The item is next; it will be handed to the player ahead of time for a gapless change.
    Prefetch,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SessionEvent {
    /// The driver must turn this queue item into a [`LoadRequest`] and call
    /// [`PlaybackSession::provide_source`]. The session knows nothing about servers.
    SourceNeeded {
        queue_id: QueueId,
        item_id: ItemId,
        purpose: SourcePurpose,
    },
    /// Something in [`PlaybackState`] other than the position changed.
    StateChanged,
    PositionChanged,
    QueueChanged,
    CommandRejected {
        command: PlaybackCommand,
        reason: &'static str,
    },
    PlayerError(PlayerError),
}

pub struct PlaybackSession {
    player: Box<dyn Player>,
    authority: Box<dyn PlaybackAuthority>,
    queue: Queue,
    state: PlaybackState,
    /// Commands an authority scheduled, earliest first.
    scheduled: Vec<(Instant, PlaybackCommand)>,
    events: Vec<SessionEvent>,
    /// The current item, while its source has been asked for and not provided yet.
    awaiting_source: Option<QueueId>,
    /// The upcoming item, while its source has been asked for and not provided yet.
    prefetching: Option<QueueId>,
    /// The upcoming item the player already holds (see [`Player::append`]).
    appended: Option<QueueId>,
    /// Subtitle files of the current and the upcoming item, until the player has the item
    /// open: only then can they be added.
    subtitle_files: HashMap<QueueId, Vec<(Url, SubMeta)>>,
}

impl PlaybackSession {
    pub fn new(player: Box<dyn Player>, authority: Box<dyn PlaybackAuthority>) -> Self {
        Self {
            player,
            authority,
            queue: Queue::new(),
            state: PlaybackState::default(),
            scheduled: Vec::new(),
            events: Vec::new(),
            awaiting_source: None,
            prefetching: None,
            appended: None,
            subtitle_files: HashMap::new(),
        }
    }

    /// Swaps who decides about commands, e.g. when joining or leaving a SyncPlay group.
    pub fn set_authority(&mut self, authority: Box<dyn PlaybackAuthority>) {
        self.authority = authority;
    }

    pub fn state(&self) -> &PlaybackState {
        &self.state
    }

    /// Tells the player how much of the picture's bottom the UI covers, so that subtitles keep
    /// clear of it. Not a playback command: it is about where things are drawn, changes
    /// nothing anyone else should know, and no authority has a say in it.
    pub fn set_covered_bottom(&mut self, fraction: f32) {
        self.player.set_covered_bottom(fraction);
    }

    pub fn queue(&self) -> &Queue {
        &self.queue
    }

    /// The single entry point for playback mutations, whatever their source.
    pub fn dispatch(&mut self, command: PlaybackCommand, source: CommandSource, now: Instant) {
        let disposition = self.consult(now, |authority, ctx| {
            authority.handle(&command, source, ctx)
        });
        match disposition {
            Disposition::Apply => self.apply(command),
            Disposition::Consumed => {}
            Disposition::Rejected(reason) => self
                .events
                .push(SessionEvent::CommandRejected { command, reason }),
        }
    }

    pub fn handle_player_event(&mut self, event: PlayerEvent, now: Instant) {
        self.consult(now, |authority, ctx| authority.on_player_event(&event, ctx));
        match event {
            PlayerEvent::Loaded { duration, tracks } => {
                if self.state.status == Status::Idle {
                    return; // a late answer for something that was stopped
                }
                self.state.status = Status::Loaded;
                self.state.duration = duration;
                self.state.tracks = tracks;
                let files = self
                    .state
                    .current
                    .and_then(|id| self.subtitle_files.remove(&id));
                for (url, meta) in files.into_iter().flatten() {
                    self.player.add_external_subtitle(url, meta);
                }
                self.changed();
                self.refresh_prefetch();
            }
            PlayerEvent::PositionChanged { pos, at } => {
                self.state.position = pos;
                self.state.position_at = Some(at);
                self.events.push(SessionEvent::PositionChanged);
            }
            PlayerEvent::Paused(paused) => {
                self.state.paused = paused;
                self.changed();
            }
            PlayerEvent::Buffering(buffering) => {
                self.state.buffering = buffering;
                self.changed();
            }
            PlayerEvent::TracksChanged(tracks) => {
                self.state.tracks = tracks;
                self.changed();
            }
            PlayerEvent::Error(error) => self.events.push(SessionEvent::PlayerError(error)),
            // The item being loaded could not be opened.
            PlayerEvent::EndOfFile {
                reason: EndReason::Error,
            } if self.state.status == Status::Loading => self.go_idle(),
            // Any other end of file while loading belongs to the item being replaced.
            PlayerEvent::EndOfFile { .. } if self.state.status != Status::Loaded => {}
            PlayerEvent::EndOfFile {
                reason: EndReason::Eof,
            } => self.item_finished(),
            PlayerEvent::EndOfFile {
                reason: EndReason::Stopped | EndReason::Error,
            } => self.go_idle(),
            PlayerEvent::Seeked | PlayerEvent::VideoParams(_) => {}
        }
    }

    /// Answers a [`SessionEvent::SourceNeeded`]. Answers for items that are no longer wanted are
    /// ignored.
    pub fn provide_source(&mut self, queue_id: QueueId, mut request: LoadRequest) {
        let subtitles = std::mem::take(&mut request.external_subtitles);
        if self.awaiting_source == Some(queue_id) || self.prefetching == Some(queue_id) {
            self.subtitle_files.insert(queue_id, subtitles);
        }
        if self.awaiting_source == Some(queue_id) {
            self.awaiting_source = None;
            let start = request.start;
            match self.player.load(request) {
                // Known before the player reports anything, so nothing read in between says
                // "at the beginning" for an item that starts in the middle.
                Ok(()) => self.state.position = start,
                Err(error) => {
                    self.events.push(SessionEvent::PlayerError(error));
                    self.go_idle();
                }
            }
        } else if self.prefetching == Some(queue_id) {
            self.prefetching = None;
            match self.player.append(request) {
                Ok(()) => self.appended = Some(queue_id),
                // Not fatal: the item is loaded the normal way when its turn comes.
                Err(error) => self.events.push(SessionEvent::PlayerError(error)),
            }
        }
    }

    /// Applies scheduled commands that are due and returns when to call again, if at all.
    pub fn poll(&mut self, now: Instant) -> Option<Instant> {
        while self.scheduled.first().is_some_and(|(at, _)| *at <= now) {
            let (_, command) = self.scheduled.remove(0);
            self.apply(command);
        }
        self.next_deadline()
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        self.scheduled.first().map(|(at, _)| *at)
    }

    pub fn take_events(&mut self) -> Vec<SessionEvent> {
        std::mem::take(&mut self.events)
    }

    /// Lets the authority look at something, then carries out what it asked the context for.
    fn consult<R>(
        &mut self,
        now: Instant,
        ask: impl FnOnce(&mut dyn PlaybackAuthority, &mut AuthorityCtx<'_>) -> R,
    ) -> R {
        let mut ctx = AuthorityCtx::new(now, &self.state);
        let answer = ask(self.authority.as_mut(), &mut ctx);
        let (scheduled, immediate) = ctx.into_parts();
        for (at, command) in scheduled {
            // After everything already scheduled for the same instant: first in, first out.
            let index = self.scheduled.partition_point(|(other, _)| *other <= at);
            self.scheduled.insert(index, (at, command));
        }
        for command in immediate {
            self.apply(command);
        }
        answer
    }

    fn apply(&mut self, command: PlaybackCommand) {
        match command {
            PlaybackCommand::Play if self.state.status == Status::Idle => self.start_current(),
            PlaybackCommand::Play => self.set_paused(false),
            PlaybackCommand::Pause => self.set_paused(true),
            PlaybackCommand::TogglePause => self.set_paused(!self.state.paused),
            PlaybackCommand::Seek(position) => {
                self.player.seek(SeekTarget(position));
                // Known before the player says so: a step pressed twice in a row counts from
                // where the first one went, and nothing shown jumps back in between.
                self.state.position = position;
                self.state.position_at = None;
                self.events.push(SessionEvent::PositionChanged);
            }
            PlaybackCommand::Stop => {
                self.player.stop();
                self.go_idle();
            }
            PlaybackCommand::SetRate(rate) => {
                self.player.set_rate(rate);
                self.state.rate = rate;
                self.changed();
            }
            PlaybackCommand::SetVolume(volume) => {
                self.player.set_volume(volume);
                self.state.volume = volume;
                self.changed();
            }
            PlaybackCommand::SetMuted(muted) => {
                self.player.set_muted(muted);
                self.state.muted = muted;
                self.changed();
            }
            PlaybackCommand::SelectTrack(kind, id) => {
                self.player.select_track(kind, id);
                // Taken as done before the player says so, so that a second choice goes on
                // from this one. What the player reports afterwards still has the last word.
                let of_kind = |track: &&mut Track| track.kind == kind;
                // Ids count within a kind.
                let offered = |id| {
                    let same = |track: &Track| track.kind == kind && track.id == id;
                    self.state.tracks.iter().any(same)
                };
                if id.is_none_or(offered) {
                    for track in self.state.tracks.iter_mut().filter(of_kind) {
                        track.selected = Some(track.id) == id;
                    }
                    self.changed();
                }
            }
            PlaybackCommand::SetQueue { items, start } => {
                self.queue.replace(items, start);
                self.events.push(SessionEvent::QueueChanged);
                self.start_current();
            }
            PlaybackCommand::Next => {
                if self.queue.advance(Advance::User).is_some() {
                    self.start_current();
                }
            }
            PlaybackCommand::Previous => {
                if self.queue.previous().is_some() {
                    self.start_current();
                }
            }
            PlaybackCommand::PlayItem(id) => {
                if self.queue.jump_to(id).is_some() {
                    self.start_current();
                }
            }
            PlaybackCommand::Enqueue { item, next } => {
                if next {
                    self.queue.insert_next(item);
                } else {
                    self.queue.append(item);
                }
                self.queue_edited();
            }
            PlaybackCommand::Remove(id) => {
                let was_current = self.state.current == Some(id);
                if self.queue.remove(id).is_some() {
                    self.events.push(SessionEvent::QueueChanged);
                    if was_current {
                        self.start_current();
                    } else {
                        self.refresh_prefetch();
                    }
                }
            }
            PlaybackCommand::Move { id, to } => {
                if self.queue.move_item(id, to) {
                    self.queue_edited();
                }
            }
            PlaybackCommand::SetRepeat(mode) => {
                self.queue.set_repeat(mode);
                self.queue_edited();
            }
            PlaybackCommand::Shuffle { seed } => {
                self.queue.shuffle(seed);
                self.queue_edited();
            }
            PlaybackCommand::Unshuffle => {
                self.queue.unshuffle();
                self.queue_edited();
            }
        }
    }

    fn set_paused(&mut self, paused: bool) {
        self.player.set_paused(paused);
        // Assumed until the player's own `Paused` event confirms it, so two quick toggles work.
        self.state.paused = paused;
        self.changed();
    }

    /// Starts the queue's current item from the beginning, or stops if there is none.
    fn start_current(&mut self) {
        let Some(item) = self.queue.current() else {
            self.player.stop();
            self.go_idle();
            return;
        };
        let (queue_id, item_id) = (item.queue_id, item.item_id.clone());
        self.begin_item(queue_id);
        self.awaiting_source = Some(queue_id);
        self.events.push(SessionEvent::SourceNeeded {
            queue_id,
            item_id,
            purpose: SourcePurpose::Play,
        });
    }

    fn begin_item(&mut self, queue_id: QueueId) {
        self.awaiting_source = None;
        self.prefetching = None;
        self.appended = None;
        // What was handed over ahead of time for this item stays.
        self.subtitle_files.retain(|id, _| *id == queue_id);
        self.state.status = Status::Loading;
        self.state.current = Some(queue_id);
        self.state.buffering = false;
        self.state.position = Duration::ZERO;
        self.state.position_at = None;
        self.state.duration = None;
        self.state.tracks.clear();
        self.changed();
    }

    fn go_idle(&mut self) {
        self.awaiting_source = None;
        self.prefetching = None;
        self.appended = None;
        self.subtitle_files.clear();
        self.state.status = Status::Idle;
        self.state.buffering = false;
        self.changed();
    }

    /// The current item played to its end.
    fn item_finished(&mut self) {
        let held = self.appended.take();
        match self.queue.advance(Advance::Auto).map(|item| item.queue_id) {
            // The player already has it and is moving on by itself; its `Loaded` follows.
            Some(next) if held == Some(next) => self.begin_item(next),
            Some(_) => self.start_current(),
            None => {
                if held.is_some() {
                    // Not reachable while every queue change goes through `refresh_prefetch`,
                    // which takes a stale item back. Kept so the player cannot run on if one
                    // ever does not.
                    self.player.stop();
                }
                self.go_idle();
            }
        }
    }

    fn queue_edited(&mut self) {
        self.events.push(SessionEvent::QueueChanged);
        self.refresh_prefetch();
    }

    /// Asks for the source of the upcoming item, unless the player holds it or it was asked for.
    fn refresh_prefetch(&mut self) {
        if self.state.status != Status::Loaded {
            return;
        }
        let upcoming = self
            .queue
            .peek_next(Advance::Auto)
            .map(|item| (item.queue_id, item.item_id.clone()));
        // The player must not go on by itself to an item that is no longer next.
        if self.appended.is_some() && self.appended != upcoming.as_ref().map(|(id, _)| *id) {
            self.player.clear_appended();
            self.appended = None;
        }
        match upcoming {
            Some((queue_id, item_id)) => {
                if self.appended != Some(queue_id) && self.prefetching != Some(queue_id) {
                    self.prefetching = Some(queue_id);
                    self.events.push(SessionEvent::SourceNeeded {
                        queue_id,
                        item_id,
                        purpose: SourcePurpose::Prefetch,
                    });
                }
            }
            None => self.prefetching = None,
        }
    }

    fn changed(&mut self) {
        if self.events.last() != Some(&SessionEvent::StateChanged) {
            self.events.push(SessionEvent::StateChanged);
        }
    }
}
