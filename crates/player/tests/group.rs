//! Somebody in a group that watches together (docs/decisions/0071): what is asked of the
//! player goes to the group, what the group says is done at its moment, and playback stays
//! where the group is. The group itself is played by the test.

// Everything in this file is test code; clippy.toml only exempts `#[test]` functions themselves.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use domain::{MediaKind, QueueId, QueueItem};
use player::{
    CommandSource, GroupAct, GroupAsk, GroupAuthority, GroupPlace, Instant, LocalAuthority,
    PlaybackCommand, PlaybackSession, PlayerEvent, SessionEvent, Status,
    fake::{Call, FakeHandle, FakePlayer, settle},
};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

struct Member {
    session: PlaybackSession,
    player: FakeHandle,
    asked: Arc<Mutex<Vec<GroupAsk>>>,
    items: Vec<QueueItem>,
    ids: Vec<QueueId>,
    start: Instant,
}

impl Member {
    /// Somebody who plays alone, with `count` items to play at hand.
    fn alone(count: usize) -> Self {
        let (player, handle) = FakePlayer::with_handle();
        let items: Vec<QueueItem> = (0..count)
            .map(|n| QueueItem::new(format!("film-{n}").as_str(), MediaKind::Video, "Film"))
            .collect();
        Self {
            session: PlaybackSession::new(Box::new(player), Box::new(LocalAuthority)),
            player: handle,
            asked: Arc::default(),
            ids: items.iter().map(|item| item.queue_id).collect(),
            items,
            start: Instant::now(),
        }
    }

    /// They join a group, which has them play the items: the first is loaded and waits.
    fn join(&mut self) {
        let asked = self.asked.clone();
        let authority = GroupAuthority::new(move |ask| asked.lock().unwrap().push(ask));
        self.session.set_authority(Box::new(authority));
        let (items, start) = (self.items.clone(), 0);
        self.told(0, PlaybackCommand::SetQueue { items, start });
    }

    /// Somebody in a group whose first item is loaded and waits.
    fn waiting(count: usize) -> Self {
        let mut member = Self::alone(count);
        member.join();
        member
    }

    /// Somebody in a group that has played its first item from the start, since the start.
    fn playing(count: usize) -> Self {
        let mut member = Self::waiting(count);
        member.told(0, member.group(GroupAct::Play, 0, 0));
        member.calls();
        member.asked();
        member
    }

    fn at(&self, millis: u64) -> Instant {
        self.start + ms(millis)
    }

    /// What the group has all do about the item this member has: be at `position` at `at`.
    fn group(&self, act: GroupAct, position: u64, at: u64) -> PlaybackCommand {
        PlaybackCommand::Group {
            act,
            entry: self.session.state().current,
            position: ms(position),
            at: self.at(at),
        }
    }

    /// The group says something, at `now`.
    fn told(&mut self, now: u64, command: PlaybackCommand) {
        let source = CommandSource::SyncPlay;
        self.session.dispatch(command, source, self.at(now));
        self.settle(now);
    }

    /// The user asks for something, at `now`.
    fn press(&mut self, now: u64, command: PlaybackCommand) -> Vec<SessionEvent> {
        let source = CommandSource::LocalUi;
        self.session.dispatch(command, source, self.at(now));
        self.settle(now)
    }

    /// The clock gets to `now`.
    fn tick(&mut self, now: u64) {
        self.session.poll(self.at(now));
        self.settle(now);
    }

    /// The player plays for `elapsed` and says where it is at `now`.
    fn play(&mut self, elapsed: u64, now: u64) {
        self.player.advance_time(ms(elapsed), self.at(now));
        self.settle(now);
    }

    /// The player says something, at `now`.
    fn hear(&mut self, now: u64, event: PlayerEvent) {
        self.player.emit(event);
        self.settle(now);
    }

    fn settle(&mut self, now: u64) -> Vec<SessionEvent> {
        let now = self.at(now);
        settle(&mut self.session, &self.player, now)
    }

    /// What the player was asked to do since this was last looked at.
    fn calls(&mut self) -> Vec<Call> {
        let calls = self.player.calls();
        self.player.clear_calls();
        calls
    }

    /// What the group was asked and told since this was last looked at.
    fn asked(&mut self) -> Vec<GroupAsk> {
        std::mem::take(&mut self.asked.lock().unwrap())
    }

    fn place(&self, position: u64, playing: bool, at: u64) -> GroupPlace {
        GroupPlace {
            entry: self.session.state().current.unwrap(),
            position: ms(position),
            playing,
            at: self.at(at),
        }
    }
}

/// The one call, which sets the speed to about `wanted`.
fn sets_speed(calls: &[Call], wanted: f64) -> bool {
    matches!(calls, [Call::SetRate(rate)] if (rate - wanted).abs() < 1e-9)
}

#[test]
fn what_the_group_plays_waits_where_it_starts_until_all_are_told_to_play() {
    let mut member = Member::waiting(2);
    // Paused before the player has it, nothing handed over ahead of time, and the group
    // hears that this member can play.
    let calls = member.calls();
    assert_eq!(calls[0], Call::SetPaused(true));
    assert!(matches!(calls[1..], [Call::Load(_)]), "{calls:?}");
    let ready = GroupAsk::Ready(member.place(0, false, 0));
    assert_eq!(member.asked(), [ready]);

    // The moment to play is half a second off: nothing until then.
    member.told(10, member.group(GroupAct::Play, 0, 510));
    assert_eq!(member.calls(), []);
    assert_eq!(member.session.next_deadline(), Some(member.at(510)));
    member.tick(509);
    assert_eq!(member.calls(), []);
    member.tick(510);
    assert_eq!(member.calls(), [Call::SetPaused(false)]);
    assert_eq!(member.asked(), []);
}

#[test]
fn what_is_asked_for_goes_to_the_group_and_is_not_done() {
    let mut member = Member::playing(2);
    let entry = member.ids[0];
    let asks = [
        (PlaybackCommand::TogglePause, GroupAsk::Pause),
        (PlaybackCommand::Pause, GroupAsk::Pause),
        (PlaybackCommand::Play, GroupAsk::Play),
        (
            PlaybackCommand::Seek(ms(30_000)),
            GroupAsk::Seek(ms(30_000)),
        ),
        (PlaybackCommand::Next, GroupAsk::Next(entry)),
        (PlaybackCommand::Previous, GroupAsk::Previous(entry)),
    ];
    for (pressed, asked) in asks {
        assert_eq!(member.press(100, pressed), []);
        assert_eq!(member.asked(), [asked]);
    }
    // Something else to play is the group's to play.
    let (items, start) = (member.items.clone(), 1);
    member.press(100, PlaybackCommand::SetQueue { items, start });
    let items = member.items.clone();
    assert_eq!(member.asked(), [GroupAsk::Queue { items, start: 1 }]);
    assert_eq!(member.calls(), []);

    // While the group stands still, the one key asks it to go on.
    member.told(200, member.group(GroupAct::Pause, 200, 200));
    member.calls();
    member.press(300, PlaybackCommand::TogglePause);
    assert_eq!(member.asked(), [GroupAsk::Play]);

    // How loud it is is this member's own, and so is to stop watching.
    member.press(400, PlaybackCommand::SetVolume(0.5));
    assert_eq!(member.calls(), [Call::SetVolume(0.5)]);
    // A group plays at one speed.
    let said = member.press(400, PlaybackCommand::SetRate(1.5));
    assert!(matches!(said[..], [SessionEvent::CommandRejected { .. }]));
    member.press(500, PlaybackCommand::Stop);
    assert_eq!(member.calls(), [Call::Stop]);
    assert_eq!(member.asked(), []);
}

#[test]
fn a_pause_and_a_place_to_go_to_are_done_at_once() {
    let mut member = Member::playing(1);
    member.play(2000, 2000);
    // Where it stands is where the group stands: nothing but the pause.
    member.told(2050, member.group(GroupAct::Pause, 2050, 2050));
    assert_eq!(member.calls(), [Call::SetPaused(true)]);
    // A picture or two from where it last said it was is somewhere else, when everybody
    // is to look at the same one.
    member.told(2060, member.group(GroupAct::Pause, 1940, 2060));
    assert_eq!(
        member.calls(),
        [Call::SetPaused(true), Call::Seek(ms(1940))]
    );
    // Paused somewhere else, it goes to where everybody stands.
    member.told(2100, member.group(GroupAct::Pause, 1500, 2100));
    assert_eq!(
        member.calls(),
        [Call::SetPaused(true), Call::Seek(ms(1500))]
    );
    assert_eq!(member.asked(), []);

    // Somebody goes elsewhere: this member goes there, waits, and says when it is there.
    member.told(3000, member.group(GroupAct::Seek, 60_000, 3000));
    assert_eq!(
        member.calls(),
        [Call::SetPaused(true), Call::Seek(ms(60_000))]
    );
    let ready = GroupAsk::Ready(member.place(60_000, false, 3000));
    assert_eq!(member.asked(), [ready]);
}

#[test]
fn playback_that_is_not_where_the_group_is_gets_there() {
    let mut member = Member::playing(1);
    // With the group to a twentieth of a second: left alone.
    member.play(2000, 2050);
    assert_eq!(member.calls(), []);
    // A third of a second behind: a quarter faster for as long as that takes to make up.
    member.play(1000, 3350);
    assert!(sets_speed(&member.calls(), 1.25));
    assert_eq!(member.session.next_deadline(), Some(member.at(4750)));
    // Not looked at again meanwhile.
    member.play(1400, 4750);
    assert_eq!(member.calls(), []);
    member.tick(4750);
    assert!(sets_speed(&member.calls(), 1.));

    // Seconds behind: it goes there in one step.
    member.play(1000, 8000);
    assert_eq!(member.calls(), [Call::Seek(ms(8000))]);
    // Ahead by a fifth of a second: slower.
    member.play(1000, 8800);
    assert!(sets_speed(&member.calls(), 0.8));
    assert_eq!(member.asked(), []);
}

#[test]
fn a_long_wait_for_data_holds_the_group_back_and_a_short_one_does_not() {
    let mut member = Member::playing(1);
    member.hear(1000, PlayerEvent::Buffering(true));
    assert_eq!(member.session.next_deadline(), Some(member.at(2000)));
    member.hear(1400, PlayerEvent::Buffering(false));
    member.tick(2000);
    assert_eq!(member.asked(), []);

    member.hear(3000, PlayerEvent::Buffering(true));
    member.tick(3999);
    assert_eq!(member.asked(), []);
    member.tick(4000);
    let waiting = GroupAsk::Waiting(member.place(0, true, 4000));
    assert_eq!(member.asked(), [waiting]);
    // Told once.
    member.tick(4500);
    assert_eq!(member.asked(), []);
    member.calls();
    member.hear(5000, PlayerEvent::Buffering(false));
    // It stands where it is and says so: the server then tells it what to do, as it
    // tells the others, and does not take it to play on by itself.
    let ready = GroupAsk::Ready(member.place(0, false, 5000));
    assert_eq!(member.asked(), [ready]);
    assert_eq!(member.calls(), [Call::SetPaused(true)]);

    // The group goes on in half a second, and this member with it.
    member.told(5100, member.group(GroupAct::Play, 0, 5600));
    assert_eq!(member.calls(), []);
    member.tick(5600);
    assert_eq!(member.calls(), [Call::SetPaused(false)]);
}

#[test]
fn what_plays_next_is_the_groups_to_say() {
    let mut member = Member::waiting(2);
    member.told(0, member.group(GroupAct::Play, 0, 0));
    // The player is given nothing ahead of time that it could go on to by itself.
    let ahead = |call: &Call| matches!(call, Call::Append(_));
    assert!(!member.calls().iter().any(ahead));
    member.asked();

    member.player.finish_current();
    member.settle(5000);
    assert_eq!(member.asked(), [GroupAsk::Next(member.ids[0])]);
    assert_eq!(member.calls(), []);
    let state = member.session.state();
    assert_eq!(
        (state.status, state.current),
        (Status::Loaded, Some(member.ids[0]))
    );

    // The group says which: it is loaded and waits, and the group hears when it is there.
    member.told(5100, PlaybackCommand::PlayItem(member.ids[1]));
    let calls = member.calls();
    assert_eq!(calls[0], Call::SetPaused(true));
    assert!(matches!(calls[1..], [Call::Load(_)]), "{calls:?}");
    assert_eq!(member.session.state().current, Some(member.ids[1]));
    let ready = GroupAsk::Ready(member.place(0, false, 5100));
    assert_eq!(member.asked(), [ready]);

    // After the last one nothing is to come, and it is over.
    member.told(5200, member.group(GroupAct::Play, 0, 5200));
    member.player.finish_current();
    member.settle(9000);
    assert_eq!(member.asked(), [GroupAsk::Next(member.ids[1])]);
    assert_eq!(member.session.state().status, Status::Idle);
}

#[test]
fn what_the_group_adds_changes_nothing_about_what_plays() {
    let mut member = Member::playing(1);
    member.play(2000, 2000);
    // The group's queue with one more after what plays: nothing is loaded, paused or
    // said for it, and it is not handed to the player ahead of time.
    let added = QueueItem::new("film-9", MediaKind::Video, "Film");
    let (next, items) = (added.queue_id, vec![member.items[0].clone(), added]);
    member.told(2100, PlaybackCommand::Requeue { items });
    assert_eq!((member.calls(), member.asked()), (vec![], vec![]));
    let queued = |member: &Member| -> Vec<QueueId> {
        let items = member.session.queue().items().iter();
        items.map(|item| item.queue_id).collect()
    };
    assert_eq!(queued(&member), [member.ids[0], next]);
    assert_eq!(member.session.state().current, Some(member.ids[0]));
    // Somebody at this member's own keys does not get to do that.
    let items = vec![member.items[0].clone()];
    member.press(2200, PlaybackCommand::Requeue { items });
    assert_eq!(queued(&member), [member.ids[0], next]);

    // At its end something is to come now: the group is asked, and it is not over.
    member.player.finish_current();
    member.settle(5000);
    assert_eq!(member.asked(), [GroupAsk::Next(member.ids[0])]);
    assert_eq!(member.session.state().status, Status::Loaded);
    member.told(5100, PlaybackCommand::PlayItem(next));
    assert_eq!(member.session.state().current, Some(next));
}

#[test]
fn a_group_that_repeats_has_the_same_again_and_not_the_end() {
    use player::RepeatMode;
    let mut member = Member::playing(1);
    member.told(100, PlaybackCommand::SetRepeat(RepeatMode::One));
    member.calls();
    // The only one ends: something is to come, the same, so it is not over.
    member.player.finish_current();
    member.settle(5000);
    assert_eq!(member.asked(), [GroupAsk::Next(member.ids[0])]);
    assert_eq!(member.session.state().status, Status::Loaded);
    // The group says it again: it is loaded anew, waits, and the group hears of it.
    member.told(5100, PlaybackCommand::PlayItem(member.ids[0]));
    let calls = member.calls();
    assert!(
        calls.iter().any(|call| matches!(call, Call::Load(_))),
        "{calls:?}"
    );
    let ready = GroupAsk::Ready(member.place(0, false, 5100));
    assert_eq!(member.asked(), [ready]);
}

#[test]
fn what_is_said_of_another_item_is_let_be_and_stopping_is_about_all() {
    let mut member = Member::playing(2);
    let (position, at) = (ms(100), member.at(100));
    let about = |act, entry| PlaybackCommand::Group {
        act,
        entry,
        position,
        at,
    };
    member.told(100, about(GroupAct::Pause, Some(member.ids[1])));
    member.told(100, about(GroupAct::Seek, None));
    assert_eq!(member.calls(), []);
    member.told(200, about(GroupAct::Stop, None));
    assert_eq!(member.calls(), [Call::Stop]);
    assert_eq!(member.session.state().status, Status::Idle);
}

#[test]
fn a_pause_takes_back_the_playing_that_was_planned() {
    let mut member = Member::waiting(1);
    member.told(0, member.group(GroupAct::Play, 0, 500));
    member.told(100, member.group(GroupAct::Pause, 0, 100));
    assert_eq!(member.session.next_deadline(), None);
    member.tick(600);
    assert!(!member.calls().contains(&Call::SetPaused(false)));
}

#[test]
fn somebody_who_comes_late_goes_to_where_the_group_is() {
    let mut member = Member::waiting(1);
    member.calls();
    // The group has played for ten seconds, from a minute in.
    member.told(10_000, member.group(GroupAct::Play, 60_000, 0));
    assert_eq!(
        member.calls(),
        [Call::Seek(ms(70_000)), Call::SetPaused(false)]
    );
}

#[test]
fn a_group_plays_at_one_speed_whatever_was_picked_before() {
    let mut member = Member::alone(1);
    member.press(0, PlaybackCommand::SetRate(1.5));
    member.calls();
    member.join();
    assert!(member.calls().contains(&Call::SetRate(1.)));
    assert!((member.session.state().rate - 1.).abs() < f64::EPSILON);
}
