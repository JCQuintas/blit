//! Watching together, Blitfin's part (docs/decisions/0071): what stands between the group a
//! server keeps and the player. The server says what the group plays and what all its
//! members do; here that is put into the player's words, and what is known of the group is
//! kept for the screens to show.

use crate::browse;
use domain::{MediaItem, MediaKind, QueueItem};
use gpui::Task;
use jellyfin::{Group, GroupCommand, GroupOrder, GroupQueue, GroupRepeat, Refusal, ServerTime};
use player::{GroupAct, PlaybackCommand, RepeatMode};
use std::time::Duration;
use web_time::Instant;

/// The group this user is in, and how this program stands to it.
pub(crate) struct Watching {
    pub group: Group,
    /// What the group plays, as the server last said.
    pub queue: Option<GroupQueue>,
    /// What the server last had all members do: where the group is has to be known by
    /// one who comes back to it too.
    pub told: Option<GroupCommand>,
    /// Whether this member watches what the group plays. It does from when it joins until
    /// it leaves the player, and again once it picks something or asks to go back.
    pub following: bool,
    /// What the server said of the items the group plays, as far as it was asked.
    pub known: Vec<MediaItem>,
    /// Takes the server's time now and then. Dropped with the group.
    pub _timing: Task<()>,
}

impl Watching {
    /// What the grid shows of it.
    pub(crate) fn shown(&self) -> browse::Watching {
        let plays = self.queue.as_ref().and_then(|queue| queue.playing);
        let queue = self.queue.as_ref().filter(|_| plays.is_some());
        browse::Watching {
            name: self.group.name.clone(),
            members: self.group.members.clone(),
            apart: !self.following && plays.is_some(),
            order: queue.map(|queue| (queue.shuffled, queue.repeat)),
        }
    }

    /// Keeps what the server said of items the group may play. Where each starts is the
    /// group's to say, not where this user once left off in it.
    pub(crate) fn know(&mut self, items: impl IntoIterator<Item = MediaItem>) {
        for mut item in items {
            if !self.known.iter().any(|known| known.id == item.id) {
                item.user_data.resume_position = Duration::ZERO;
                self.known.push(item);
            }
        }
    }
}

/// What a group is called that `user` starts, as the server's own client calls it.
pub(crate) fn group_name(user: &str) -> String {
    format!("{user}'s group")
}

/// What the group plays, as the player takes it: the entries of its queue in their order,
/// what the server said of each, and which of them plays. What the server said nothing of
/// is left out, which is what this user may not see. `None` where nothing plays, or the
/// one that does is of those.
pub(crate) fn to_play(
    queue: &GroupQueue,
    known: &[MediaItem],
) -> Option<(Vec<QueueItem>, Vec<MediaItem>, usize)> {
    let playing = queue.entries.get(queue.playing?)?.0;
    let (mut entries, mut items, mut start) = (Vec::new(), Vec::new(), None);
    for (entry, id) in &queue.entries {
        let Some(item) = known.iter().find(|known| &known.id == id) else {
            continue;
        };
        if *entry == playing {
            start = Some(entries.len());
        }
        entries.push(QueueItem {
            queue_id: *entry,
            item_id: id.clone(),
            kind: MediaKind::Video,
            title: browse::playing_title(item),
        });
        items.push(item.clone());
    }
    Some((entries, items, start?))
}

/// Where in its item the group is at `now`: going by what the server last had its members
/// do about the item that plays, or by what it said of the queue where that is the later
/// word. Without the server's time, where it was then.
pub(crate) fn where_now(
    queue: &GroupQueue,
    told: Option<&GroupCommand>,
    now: Option<ServerTime>,
) -> Duration {
    let entry = queue.playing.and_then(|playing| queue.entries.get(playing));
    let entry = entry.map(|(entry, _)| *entry);
    let about_it = |told: &&GroupCommand| {
        told.entry == entry && told.at >= queue.as_of && told.order != GroupOrder::Stop
    };
    let (position, since, playing) = match told.filter(about_it) {
        Some(told) => (told.position, told.at, told.order == GroupOrder::Play),
        None => (queue.position, queue.as_of, queue.is_playing),
    };
    // A moment that is still to come, as that of a word to play is, counts as now.
    let gone = now.filter(|_| playing);
    let gone = gone.and_then(|now| (now - since).to_std().ok());
    position + gone.unwrap_or_default()
}

/// What the server has all members do, as the player takes it, with the moment by this
/// machine's clock.
pub(crate) fn told(command: &GroupCommand, at: Instant) -> PlaybackCommand {
    let act = match command.order {
        GroupOrder::Play => GroupAct::Play,
        GroupOrder::Pause => GroupAct::Pause,
        GroupOrder::Seek => GroupAct::Seek,
        GroupOrder::Stop => GroupAct::Stop,
    };
    PlaybackCommand::Group {
        act,
        entry: command.entry,
        position: command.position,
        at,
    }
}

/// How a group goes on, in the player's words.
pub(crate) fn repeat_mode(repeat: GroupRepeat) -> RepeatMode {
    match repeat {
        GroupRepeat::Off => RepeatMode::Off,
        GroupRepeat::All => RepeatMode::All,
        GroupRepeat::One => RepeatMode::One,
    }
}

/// And the player's, in the server's.
pub(crate) fn group_repeat(mode: RepeatMode) -> GroupRepeat {
    match mode {
        RepeatMode::Off => GroupRepeat::Off,
        RepeatMode::All => GroupRepeat::All,
        RepeatMode::One => GroupRepeat::One,
    }
}

/// Why the server turned something down, for whoever looks at the screen.
pub(crate) fn refused(why: Refusal) -> &'static str {
    match why {
        Refusal::NotInGroup => "You are not in that group any more.",
        Refusal::GroupGone => "That group is no more.",
        Refusal::NoAccess => "The group plays something this user may not see.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::tests::item;
    use domain::{ItemId, ItemKind, QueueId};

    fn queue(items: &[&str], playing: Option<usize>, is_playing: bool) -> GroupQueue {
        GroupQueue {
            entries: items
                .iter()
                .map(|id| (QueueId::fresh(), ItemId::from(*id)))
                .collect(),
            playing,
            position: Duration::from_secs(60),
            is_playing,
            as_of: "2026-12-25T15:00:00Z".parse().unwrap(),
            anew: true,
            shuffled: false,
            repeat: jellyfin::GroupRepeat::Off,
        }
    }

    fn known(names: &[&str]) -> Vec<MediaItem> {
        let known = |name: &&str| {
            let mut known = item(ItemKind::Movie, name);
            known.id = ItemId::from(*name);
            known
        };
        names.iter().map(known).collect()
    }

    #[test]
    fn how_a_group_plays_is_shown_while_it_plays_something() {
        let mut watching = Watching {
            group: Group {
                id: "0f8fad5b-d9cb-469f-a165-70867728950e".parse().unwrap(),
                name: "ada's group".to_owned(),
                state: jellyfin::GroupState::Idle,
                members: vec!["ada".to_owned()],
            },
            queue: None,
            told: None,
            following: true,
            known: Vec::new(),
            _timing: Task::ready(()),
        };
        // Nothing picked yet, or all of it stopped: nothing to put in an order or add to.
        assert_eq!(watching.shown().order, None);
        watching.queue = Some(queue(&["a"], None, false));
        assert_eq!(watching.shown().order, None);
        let mut plays = queue(&["a", "b"], Some(0), true);
        (plays.shuffled, plays.repeat) = (true, GroupRepeat::One);
        watching.queue = Some(plays);
        let shown = watching.shown();
        assert_eq!(shown.order, Some((true, GroupRepeat::One)));
        // To one who watches it, it is not apart.
        assert!(!shown.apart);
        // The server's word for going round and the player's are one another's.
        for repeat in [GroupRepeat::Off, GroupRepeat::All, GroupRepeat::One] {
            assert_eq!(group_repeat(repeat_mode(repeat)), repeat);
        }
    }

    #[test]
    fn what_the_group_plays_is_the_queue_as_far_as_this_user_may_see_it() {
        let group = queue(&["a", "b", "c"], Some(2), false);
        let (entries, items, start) = to_play(&group, &known(&["c", "a"])).unwrap();
        // In the group's order, under the group's ids for its entries, without the one
        // the server said nothing of; and the one that plays is found among the rest.
        let ids: Vec<&str> = items.iter().map(|item| item.id.0.as_str()).collect();
        assert_eq!(ids, ["a", "c"]);
        assert_eq!(entries[0].queue_id, group.entries[0].0);
        assert_eq!(entries[1].queue_id, group.entries[2].0);
        assert_eq!((start, entries[1].title.as_str()), (1, "c"));
        // Nothing where the one that plays is not to be seen, or nothing plays.
        assert!(to_play(&group, &known(&["a", "b"])).is_none());
        assert!(to_play(&queue(&["a"], None, false), &known(&["a"])).is_none());
    }

    #[test]
    fn where_the_group_is_goes_on_while_it_plays() {
        let later: ServerTime = "2026-12-25T15:00:10Z".parse().unwrap();
        let (minute, more) = (Duration::from_secs(60), Duration::from_secs(70));
        let playing = queue(&["a", "b"], Some(0), true);
        assert_eq!(where_now(&playing, None, Some(later)), more);
        // Paused, it is where it was; and so it counts while the time is not known.
        let paused = queue(&["a"], Some(0), false);
        assert_eq!(where_now(&paused, None, Some(later)), minute);
        assert_eq!(where_now(&playing, None, None), minute);
        // A clock that says it is earlier than then moves nothing back.
        let earlier: ServerTime = "2026-12-25T14:59:00Z".parse().unwrap();
        assert_eq!(where_now(&playing, None, Some(earlier)), minute);

        // What all were told to do since then is the later word: played on from five
        // minutes in, four seconds ago.
        let mut told = GroupCommand {
            order: GroupOrder::Play,
            entry: Some(paused.entries[0].0),
            at: "2026-12-25T15:00:06Z".parse().unwrap(),
            position: Duration::from_secs(300),
        };
        let now = Duration::from_secs(304);
        assert_eq!(where_now(&paused, Some(&told), Some(later)), now);
        // Told to stand there, it stands there.
        told.order = GroupOrder::Seek;
        let there = Duration::from_secs(300);
        assert_eq!(where_now(&paused, Some(&told), Some(later)), there);
        // A word about another entry, or one from before the queue was said, is not
        // about what plays now.
        told.entry = Some(playing.entries[1].0);
        assert_eq!(where_now(&playing, Some(&told), Some(later)), more);
        told.entry = Some(playing.entries[0].0);
        told.at = "2026-12-25T14:59:00Z".parse().unwrap();
        assert_eq!(where_now(&playing, Some(&told), Some(later)), more);
    }

    #[test]
    fn what_is_kept_of_an_item_starts_where_the_group_says() {
        let mut film = known(&["a"]).remove(0);
        film.user_data.resume_position = Duration::from_secs(300);
        let mut watching = Watching {
            group: Group {
                id: "bbce4ffe68a44c2daf3636c4dcaeb9cc".parse().unwrap(),
                name: group_name("ada"),
                state: jellyfin::GroupState::Idle,
                members: vec!["ada".to_owned()],
            },
            queue: None,
            told: None,
            following: false,
            known: Vec::new(),
            _timing: Task::ready(()),
        };
        watching.know([film.clone(), film]);
        assert_eq!(watching.known.len(), 1);
        assert!(watching.known[0].user_data.resume_position.is_zero());
        // Nothing plays: there is nothing to be apart from.
        assert!(!watching.shown().apart);
        watching.queue = Some(queue(&["a"], Some(0), true));
        assert!(watching.shown().apart);
        assert_eq!(watching.shown().name, "ada's group");
    }
}
