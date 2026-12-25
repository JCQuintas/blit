//! Watching together: the authority of somebody in a group (docs/decisions/0071).
//!
//! In a group no player does what its own user asks. What is asked goes to whoever runs the
//! group ([`GroupAsk`], through the function this is made with), and what the group has all
//! its members do comes back as [`PlaybackCommand::Group`], with the moment to do it at.
//! This also says when this member can play and when it has to wait for data, asks for the
//! next item when one ends, and keeps playback in step with where the group is.
//!
//! Who runs the group is not known here: a Jellyfin server does, and Blitfin stands between.

use crate::{
    authority::{AuthorityCtx, CommandSource, Disposition, PlaybackAuthority, PlaybackCommand},
    player::{EndReason, PlayerEvent},
    session::{PlaybackState, Status},
};
use domain::{QueueId, QueueItem};
use std::time::Duration;
use web_time::Instant;

/// How far from the group playback may be and still count as with it.
const IN_STEP: Duration = Duration::from_millis(100);
/// How far from where the group stands a member that stands may be: less than a picture
/// of any film lasts, so that all look at the same one.
const AT_REST: Duration = Duration::from_millis(20);
/// How far from where the group goes on playback may be without going there first.
const NEAR: Duration = Duration::from_millis(400);
/// From how far off playback goes to where the group is in one step. Nearer than that it
/// runs a little faster or slower until it is there, which nobody notices.
const JUMP_FROM: Duration = Duration::from_secs(1);
/// How much faster or slower it runs at most, of its speed.
const NUDGE: f64 = 0.25;
/// How long playback is left alone after it was put right, before it is looked at again.
const SETTLE: Duration = Duration::from_millis(750);
/// How long playback has to stand still for want of data before the group is held back
/// for it. A shorter stop is caught up with.
const STALL: Duration = Duration::from_secs(1);

/// Why something is not done in a group, as a screen says it.
const ONE_SPEED: &str = "Everybody watching together plays at one speed";
const NOT_TOGETHER: &str = "Not while watching together";

/// What a group has all its members do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupAct {
    Play,
    Pause,
    /// Go to the place and wait there: the group plays on once all have said they can.
    Seek,
    Stop,
}

/// Where a member is in what the group plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupPlace {
    pub entry: QueueId,
    pub position: Duration,
    /// Whether it plays, or would if it had the data.
    pub playing: bool,
    /// When that was so.
    pub at: Instant,
}

/// What a member asks of its group, or tells it.
#[derive(Clone, Debug, PartialEq)]
pub enum GroupAsk {
    Play,
    Pause,
    Seek(Duration),
    /// Other things to play, beginning with the one at `start`.
    Queue {
        items: Vec<QueueItem>,
        start: usize,
    },
    /// What comes after this entry, which is the one that plays.
    Next(QueueId),
    Previous(QueueId),
    /// This member has to wait for data.
    Waiting(GroupPlace),
    /// This member can play from where it is.
    Ready(GroupPlace),
}

pub struct GroupAuthority {
    ask: Box<dyn FnMut(GroupAsk) + Send>,
    /// Since when the group plays and from where: where it is now follows from the two.
    playing: Option<(Instant, Duration)>,
    /// The group waits to hear that this member can play.
    owes_ready: bool,
    /// Since when playback has stood still for want of data, and whether the group was told.
    stalled: Option<(Instant, bool)>,
    /// Until when playback is left alone after it was put right.
    settling: Option<Instant>,
}

impl GroupAuthority {
    /// `ask` is given what this member asks of its group and tells it, as it comes up.
    pub fn new(ask: impl FnMut(GroupAsk) + Send + 'static) -> Self {
        Self {
            ask: Box::new(ask),
            playing: None,
            owes_ready: false,
            stalled: None,
            settling: None,
        }
    }

    /// Tells the group that this member can play from where it is, and stands there until
    /// the group says what to do. One that says it is ready and plays is told nothing
    /// more, the others being told to play on with it: a word to pause that was on its way
    /// then stops it for good (seen 2026-12, two members stalling at once). One that
    /// stands is always told.
    fn ready(&mut self, ctx: &mut AuthorityCtx<'_>) {
        self.owes_ready = false;
        let Some(place) = place(ctx.state(), ctx.now()) else {
            return;
        };
        if place.playing {
            ctx.apply(PlaybackCommand::Pause);
        }
        (self.ask)(GroupAsk::Ready(GroupPlace {
            playing: false,
            ..place
        }));
    }

    /// What the group said, done.
    fn told(&mut self, command: &PlaybackCommand, ctx: &mut AuthorityCtx<'_>) -> Disposition {
        let (state, now) = (ctx.state().clone(), ctx.now());
        let PlaybackCommand::Group {
            act,
            entry,
            position,
            at,
        } = *command
        else {
            // Something else to play: it waits where it starts until the group says to play.
            if matches!(
                command,
                PlaybackCommand::SetQueue { .. } | PlaybackCommand::PlayItem(_)
            ) {
                self.begin(&state, ctx);
                self.owes_ready = true;
                ctx.apply(PlaybackCommand::Pause);
            }
            return Disposition::Apply;
        };
        // About something this member does not play, as what was said last of an item that
        // is over. Stopping is about everything.
        if act != GroupAct::Stop && entry != state.current {
            return Disposition::Consumed;
        }
        self.begin(&state, ctx);
        let loaded = state.status == Status::Loaded;
        let far = |from: Duration, to: Duration, more_than: Duration| {
            loaded && from.abs_diff(to) > more_than
        };
        let here = position_at(&state, now);
        match act {
            GroupAct::Play if at > now => {
                // Nothing moves until the moment comes, wherever this member was.
                if !state.paused {
                    ctx.apply(PlaybackCommand::Pause);
                }
                if far(here, position, NEAR) {
                    ctx.apply(PlaybackCommand::Seek(position));
                }
                ctx.schedule_at(at, PlaybackCommand::Play);
                self.playing = Some((at, position));
            }
            // The group plays already, as for somebody who comes late.
            GroupAct::Play => {
                let there = position + now.saturating_duration_since(at);
                if far(here, there, NEAR) {
                    ctx.apply(PlaybackCommand::Seek(there));
                    self.settling = Some(now + SETTLE);
                }
                ctx.apply(PlaybackCommand::Play);
                self.playing = Some((at, position));
            }
            GroupAct::Pause => {
                ctx.apply(PlaybackCommand::Pause);
                // Everybody stands at the same picture: each played on for as long as
                // the word took to get to it.
                if far(here, position, AT_REST) {
                    ctx.apply(PlaybackCommand::Seek(position));
                }
            }
            GroupAct::Seek => {
                ctx.apply(PlaybackCommand::Pause);
                if loaded {
                    ctx.apply(PlaybackCommand::Seek(position));
                }
                // Said once the player is there, or once it has the item.
                self.owes_ready = true;
            }
            GroupAct::Stop => ctx.apply(PlaybackCommand::Stop),
        }
        Disposition::Consumed
    }

    /// Before anything the group says is done: what was planned for the last thing it said
    /// no longer holds, and a group plays at one speed.
    fn begin(&mut self, state: &PlaybackState, ctx: &mut AuthorityCtx<'_>) {
        ctx.cancel_scheduled();
        if state.rate != 1. {
            ctx.apply(PlaybackCommand::SetRate(1.));
        }
        self.playing = None;
        self.owes_ready = false;
        self.stalled = None;
        self.settling = None;
    }

    /// Puts playback right where it is not where the group is.
    fn keep_in_step(&mut self, pos: Duration, at: Instant, ctx: &mut AuthorityCtx<'_>) {
        let Some((since, from)) = self.playing else {
            return;
        };
        let (state, now) = (ctx.state(), ctx.now());
        let settled = self.settling.is_none_or(|until| now >= until);
        let plays = state.status == Status::Loaded && !state.paused && !state.buffering;
        if !plays || !settled || at < since {
            return;
        }
        let wanted = from + (at - since);
        let behind = wanted.as_secs_f64() - pos.as_secs_f64();
        if behind.abs() < IN_STEP.as_secs_f64() {
            return;
        }
        if behind.abs() >= JUMP_FROM.as_secs_f64() {
            let there = wanted + now.saturating_duration_since(at);
            ctx.apply(PlaybackCommand::Seek(there));
            self.settling = Some(now + SETTLE);
            return;
        }
        let faster = behind.clamp(-NUDGE, NUDGE);
        let lasts = Duration::from_secs_f64(behind / faster);
        ctx.apply(PlaybackCommand::SetRate(1. + faster));
        ctx.schedule_at(now + lasts, PlaybackCommand::SetRate(1.));
        self.settling = Some(now + lasts + SETTLE);
    }
}

/// Where playback is at `now`, going by when the player last said.
fn position_at(state: &PlaybackState, now: Instant) -> Duration {
    let moving = state.status == Status::Loaded && !state.paused && !state.buffering;
    let since = state.position_at.filter(|_| moving);
    state.position + since.map_or(Duration::ZERO, |at| now.saturating_duration_since(at))
}

fn place(state: &PlaybackState, now: Instant) -> Option<GroupPlace> {
    Some(GroupPlace {
        entry: state.current?,
        position: position_at(state, now),
        playing: !state.paused,
        at: now,
    })
}

impl PlaybackAuthority for GroupAuthority {
    fn handle(
        &mut self,
        command: &PlaybackCommand,
        source: CommandSource,
        ctx: &mut AuthorityCtx<'_>,
    ) -> Disposition {
        if source == CommandSource::SyncPlay {
            return self.told(command, ctx);
        }
        let current = ctx.state().current;
        let ask = match command {
            PlaybackCommand::Play => GroupAsk::Play,
            PlaybackCommand::Pause => GroupAsk::Pause,
            PlaybackCommand::TogglePause if self.playing.is_some() => GroupAsk::Pause,
            PlaybackCommand::TogglePause => GroupAsk::Play,
            PlaybackCommand::Seek(to) => GroupAsk::Seek(*to),
            PlaybackCommand::SetQueue { items, start } => GroupAsk::Queue {
                items: items.clone(),
                start: *start,
            },
            PlaybackCommand::Next | PlaybackCommand::Previous => {
                let Some(entry) = current else {
                    return Disposition::Consumed;
                };
                if *command == PlaybackCommand::Next {
                    GroupAsk::Next(entry)
                } else {
                    GroupAsk::Previous(entry)
                }
            }
            // This member's own: how loud it is, which tracks, and to stop watching.
            PlaybackCommand::Stop
            | PlaybackCommand::SetVolume(_)
            | PlaybackCommand::SetMuted(_)
            | PlaybackCommand::SelectTrack(..) => return Disposition::Apply,
            PlaybackCommand::SetRate(_) => {
                return Disposition::Rejected(ONE_SPEED);
            }
            PlaybackCommand::PlayItem(_)
            | PlaybackCommand::Enqueue { .. }
            | PlaybackCommand::Remove(_)
            | PlaybackCommand::Move { .. }
            | PlaybackCommand::Requeue { .. }
            | PlaybackCommand::SetRepeat(_)
            | PlaybackCommand::Shuffle { .. }
            | PlaybackCommand::Unshuffle
            | PlaybackCommand::Group { .. } => {
                return Disposition::Rejected(NOT_TOGETHER);
            }
        };
        (self.ask)(ask);
        Disposition::Consumed
    }

    fn on_player_event(&mut self, event: &PlayerEvent, ctx: &mut AuthorityCtx<'_>) {
        let (status, now) = (ctx.state().status, ctx.now());
        match event {
            // Every time the player has the item, which it also has anew after another
            // quality was picked: the group then says where it is.
            PlayerEvent::Loaded { .. } if status != Status::Idle => self.ready(ctx),
            PlayerEvent::Seeked if self.owes_ready && status == Status::Loaded => self.ready(ctx),
            PlayerEvent::Buffering(true) if self.playing.is_some() && self.stalled.is_none() => {
                self.stalled = Some((now, false));
                ctx.wake_at(now + STALL);
            }
            PlayerEvent::Buffering(false) => {
                if let Some((_, true)) = self.stalled.take() {
                    self.ready(ctx);
                }
            }
            PlayerEvent::PositionChanged { pos, at } => self.keep_in_step(*pos, *at, ctx),
            PlayerEvent::EndOfFile {
                reason: EndReason::Eof,
            } if status == Status::Loaded => {
                self.playing = None;
                if let Some(entry) = ctx.state().current {
                    (self.ask)(GroupAsk::Next(entry));
                }
            }
            _ => {}
        }
    }

    fn on_wake(&mut self, ctx: &mut AuthorityCtx<'_>) {
        let (state, now) = (ctx.state(), ctx.now());
        if let Some((since, told @ false)) = &mut self.stalled
            && state.buffering
            && now >= *since + STALL
        {
            *told = true;
            if let Some(place) = place(state, now) {
                (self.ask)(GroupAsk::Waiting(place));
            }
        }
    }

    fn advances(&self) -> bool {
        false
    }
}
