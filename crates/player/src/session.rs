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
        EndReason, LateFrames, LoadRequest, Player, PlayerError, PlayerEvent, SeekTarget, SubMeta,
        Track, TrackId, TrackKind,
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
    /// The sound leaves undecoded, for a receiver to decode.
    pub passed_through: bool,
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
            passed_through: false,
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
    /// When the authority asked to be looked in on again.
    wake: Option<Instant>,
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
    /// What was chosen by hand since the queue was set, to choose the like of it in what
    /// follows: for a kind of track its language, or `None` for none of that kind. By
    /// language, since the tracks of the next file are others.
    wished: HashMap<TrackKind, Option<String>>,
    /// What plays stays at its end until somebody says what next
    /// ([`PlaybackSession::set_waits`]).
    waits: bool,
}

fn in_language(language: Option<&str>, wanted: &str) -> bool {
    // ponytail: the same code both times ("eng" and "eng"). Tell "en" and "eng" to be the
    // same when files turn up that say it the other way.
    language.is_some_and(|language| language.eq_ignore_ascii_case(wanted))
}

/// The track of `kind` to switch to for `wish` to hold, where it does not hold yet and can:
/// `Some(None)` is none of them. A language nothing is in leaves things as they are.
fn wished_track(tracks: &[Track], kind: TrackKind, wish: Option<&str>) -> Option<Option<TrackId>> {
    let mut of_kind = tracks.iter().filter(|track| track.kind == kind);
    let on = tracks
        .iter()
        .find(|track| track.kind == kind && track.selected);
    let Some(wanted) = wish else {
        return on.map(|_| None);
    };
    if on.is_some_and(|track| in_language(track.language.as_deref(), wanted)) {
        return None;
    }
    of_kind
        .find(|track| in_language(track.language.as_deref(), wanted))
        .map(|track| Some(track.id))
}

/// Says which of the subtitle `files` about to be added is switched to, where subtitles were
/// chosen by hand: none of them if the wish is for none or holds already among `tracks`,
/// else the first in the language wished for. With no file in it they stay as they came.
fn wish_among_files(wish: Option<&str>, tracks: &[Track], files: &mut [(Url, SubMeta)]) {
    let wanted = |language: Option<&str>| wish.is_some_and(|wish| in_language(language, wish));
    let met = tracks.iter().any(|track| {
        track.kind == TrackKind::Subtitle && track.selected && wanted(track.language.as_deref())
    });
    let first = files
        .iter()
        .position(|(_, meta)| wanted(meta.language.as_deref()));
    if wish.is_some() && !met && first.is_none() {
        return;
    }
    for (at, (_, meta)) in files.iter_mut().enumerate() {
        meta.selected = !met && Some(at) == first;
    }
}

impl PlaybackSession {
    pub fn new(player: Box<dyn Player>, authority: Box<dyn PlaybackAuthority>) -> Self {
        Self {
            player,
            authority,
            queue: Queue::new(),
            state: PlaybackState::default(),
            scheduled: Vec::new(),
            wake: None,
            events: Vec::new(),
            awaiting_source: None,
            prefetching: None,
            appended: None,
            subtitle_files: HashMap::new(),
            wished: HashMap::new(),
            waits: false,
        }
    }

    /// Whether what plays stays at its end while something follows it, until somebody
    /// asks for that, and does not go on by itself. Not a playback command: it is about
    /// who watches here, and a group they watch with goes on as the group does.
    pub fn set_waits(&mut self, waits: bool) {
        self.waits = waits;
        self.refresh_prefetch();
    }

    /// Whether the queue goes on by itself when an item ends.
    fn advances(&self) -> bool {
        self.authority.advances() && !self.waits
    }

    /// Notes something chosen by hand that is no track of the player's to switch to, as
    /// subtitles are that a source draws into the picture: by its language, to choose the
    /// like of it in what follows, and not what was chosen before it. With no language
    /// said, nothing is wished.
    pub fn wish(&mut self, kind: TrackKind, language: Option<String>) {
        match language {
            Some(language) => self.wished.insert(kind, Some(language)),
            None => self.wished.remove(&kind),
        };
    }

    /// Switches to what was chosen by hand earlier in this queue, among the tracks of the
    /// item just opened.
    fn follow_wishes(&mut self) {
        for kind in [TrackKind::Audio, TrackKind::Subtitle] {
            let Some(wish) = self.wished.get(&kind) else {
                continue;
            };
            let Some(id) = wished_track(&self.state.tracks, kind, wish.as_deref()) else {
                continue;
            };
            self.player.select_track(kind, id);
            let of_kind = |track: &&mut Track| track.kind == kind;
            for track in self.state.tracks.iter_mut().filter(of_kind) {
                track.selected = Some(track.id) == id;
            }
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

    /// Tells the player how big subtitles are to be, in times its own size for them. About
    /// what is drawn, as the one above.
    pub fn set_subtitle_scale(&mut self, times: f32) {
        self.player.set_subtitle_scale(times);
    }

    /// Tells the player how subtitles are to look. About what is drawn, as the one above.
    pub fn set_subtitle_look(&mut self, look: crate::SubtitleLook) {
        self.player.set_subtitle_look(look);
    }

    /// Whether the player can hand sound on undecoded at all.
    pub fn can_pass_through(&self) -> bool {
        self.player.can_pass_through()
    }

    /// What the player counts of frames that came late, for measuring.
    pub fn late_frames(&self) -> Option<LateFrames> {
        self.player.late_frames()
    }

    /// Has the player hand compressed surround sound on undecoded where it can, or decode
    /// everything. Not a playback command either: it is about this machine's audio device.
    pub fn set_passthrough(&mut self, on: bool) {
        self.player.set_passthrough(on);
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
                self.follow_wishes();
                let files = self
                    .state
                    .current
                    .and_then(|id| self.subtitle_files.remove(&id));
                let mut files = files.unwrap_or_default();
                if let Some(wish) = self.wished.get(&TrackKind::Subtitle) {
                    wish_among_files(wish.as_deref(), &self.state.tracks, &mut files);
                }
                for (url, meta) in files {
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
            PlayerEvent::AudioPassedThrough(passed) => {
                self.state.passed_through = passed;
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
        if self.wake.is_some_and(|at| at <= now) {
            self.wake = None;
            self.consult(now, |authority, ctx| authority.on_wake(ctx));
        }
        self.next_deadline()
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        let scheduled = self.scheduled.first().map(|(at, _)| *at);
        match (scheduled, self.wake) {
            (Some(scheduled), Some(wake)) => Some(scheduled.min(wake)),
            (scheduled, wake) => scheduled.or(wake),
        }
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
        let AuthorityCtx {
            scheduled,
            immediate,
            cancel,
            wake,
            ..
        } = ctx;
        if cancel {
            self.scheduled.clear();
        }
        self.wake = wake.or(self.wake);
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
                // Wished for in what follows too. A track that says no language cannot be
                // found again by it, so nothing is wished then.
                let language = id.map(|id| {
                    let same = |track: &&Track| track.kind == kind && track.id == id;
                    let chosen = self.state.tracks.iter().find(same);
                    chosen.and_then(|track| track.language.clone())
                });
                match language {
                    Some(None) => self.wished.remove(&kind),
                    wish => self.wished.insert(kind, wish.flatten()),
                };
                if id.is_none_or(offered) {
                    for track in self.state.tracks.iter_mut().filter(of_kind) {
                        track.selected = Some(track.id) == id;
                    }
                    self.changed();
                }
            }
            PlaybackCommand::SetQueue { items, start } => {
                // Other things to play: what was chosen for the last ones says nothing here.
                self.wished.clear();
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
            PlaybackCommand::Requeue { items } => {
                if self.queue.relist(items) {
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
            // What a group says is done by the authority of somebody in one, in commands
            // of the other kinds. Alone it says nothing.
            PlaybackCommand::Group { .. } => {}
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
        // Somebody else says what plays next, and nothing is over while something is to
        // come: this stays as it is, at its end, until they do.
        if !self.advances() && self.queue.peek_next(Advance::Auto).is_some() {
            return;
        }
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
        if !self.advances() {
            // The player must not go on by itself at all.
            if self.appended.take().is_some() {
                self.player.clear_appended();
            }
            self.prefetching = None;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn track(kind: TrackKind, id: i64, language: Option<&str>, selected: bool) -> Track {
        Track {
            id: TrackId(id),
            kind,
            title: None,
            language: language.map(str::to_owned),
            codec: None,
            notes: Default::default(),
            selected,
        }
    }

    #[test]
    fn a_wish_names_the_track_to_switch_to_only_where_it_does_not_hold() {
        use TrackKind::{Audio, Subtitle};
        let tracks = [
            track(Audio, 1, Some("eng"), true),
            track(Audio, 2, Some("POR"), false),
            track(Subtitle, 1, Some("eng"), true),
            track(Subtitle, 2, None, false),
        ];
        let to = |kind, wish| wished_track(&tracks, kind, wish);
        assert_eq!(to(Audio, Some("por")), Some(Some(TrackId(2))));
        // On already; and a language nothing is in.
        assert_eq!(to(Audio, Some("eng")), None);
        assert_eq!(to(Audio, Some("jpn")), None);
        // None of a kind: something to do only while one is on.
        assert_eq!(to(Subtitle, None), Some(None));
        assert_eq!(wished_track(&tracks[..2], Subtitle, None), None);
    }

    #[test]
    fn a_wish_decides_which_subtitle_file_is_switched_to() {
        let file = |name: &str, language: &str, selected: bool| {
            let meta = SubMeta {
                title: None,
                language: Some(language.to_owned()),
                selected,
            };
            (Url::parse(&format!("fake://{name}")).unwrap(), meta)
        };
        // As the source has them: the first is its pick.
        let came = || {
            vec![
                file("a", "eng", true),
                file("b", "por", false),
                file("c", "por", false),
            ]
        };
        let switched_to = |wish: Option<&str>, tracks: &[Track]| -> Vec<bool> {
            let mut files = came();
            wish_among_files(wish, tracks, &mut files);
            files.iter().map(|(_, meta)| meta.selected).collect()
        };
        // The first in the language, and only that one.
        assert_eq!(switched_to(Some("por"), &[]), [false, true, false]);
        // None wished for: none.
        assert_eq!(switched_to(None, &[]), [false, false, false]);
        // A track inside the file is on in that language already: none of the files.
        let inside = [track(TrackKind::Subtitle, 1, Some("por"), true)];
        assert_eq!(switched_to(Some("por"), &inside), [false, false, false]);
        // A language none of them is in: as they came.
        assert_eq!(switched_to(Some("jpn"), &[]), [true, false, false]);
    }
}
