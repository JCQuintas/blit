//! Watching together: the server's groups, which it calls SyncPlay (docs/decisions/0071).
//!
//! Somebody makes a group and others join it. What one member asks for (play this, pause,
//! go there) goes to the server, which tells every member over the socket what to do, where
//! in the item, and when by its own clock ([`GroupCommand`]). Each member plays its own
//! stream and says when it is ready or has to wait for data ([`GroupReport`]); the server
//! holds the others back meanwhile. Nothing here plays or keeps time: this is what is sent
//! and what is read. Seen on a 12.4.0 server, message for message.

use crate::{
    Error, Incoming, Jellyfin, Result, ServerTime,
    items::{item_id, parse_id, ticks as from_ticks},
    reporting::ticks as to_ticks,
};
use domain::{ItemId, QueueId};
use jellyfin_api::types;
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

/// Which group, as the server names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GroupId(Uuid);

impl std::str::FromStr for GroupId {
    type Err = Error;

    fn from_str(id: &str) -> Result<Self> {
        let id = Uuid::parse_str(id).map_err(|_| Error::invalid("a group's id"))?;
        Ok(Self(id))
    }
}

/// A group as the server lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub id: GroupId,
    pub name: String,
    pub state: GroupState,
    /// Who is in it, by name.
    pub members: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupState {
    /// Nothing was picked to play.
    Idle,
    /// Somebody is not ready: loading, seeking, or short of data.
    Waiting,
    Paused,
    Playing,
}

/// What the server has every member do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupOrder {
    Play,
    Pause,
    /// Go to the position and wait there: the server says to play once all have said they
    /// are ready.
    Seek,
    Stop,
}

/// What every member does at one moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupCommand {
    pub order: GroupOrder,
    /// The entry of the group's queue this is about. None before anything was picked.
    pub entry: Option<QueueId>,
    /// When, by the server's clock. For playing, a moment ahead; for the rest, at once.
    pub at: ServerTime,
    /// Where in the item the group is at that moment.
    pub position: Duration,
}

/// How a group goes on at the end of what it plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GroupRepeat {
    /// It stops after the last.
    #[default]
    Off,
    /// The same again.
    One,
    /// From the first again after the last.
    All,
}

/// What the group plays through, and where it stands in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupQueue {
    /// Each entry by the server's id for it, and the item it is.
    pub entries: Vec<(QueueId, ItemId)>,
    /// Which entry the group is at.
    pub playing: Option<usize>,
    /// Where in that entry the group was at `as_of`.
    pub position: Duration,
    /// Whether it went on playing from there, which it does for somebody who joins late.
    pub is_playing: bool,
    pub as_of: ServerTime,
    /// The entry it is at starts anew: something was picked, or the group went on to the
    /// next or back. Not so where only the rest changed (something added, the order, the
    /// repeating): what plays plays on then.
    pub anew: bool,
    /// The order is one the server drew, not the one things were added in.
    pub shuffled: bool,
    pub repeat: GroupRepeat,
}

/// Why the server turned something down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    NotInGroup,
    GroupGone,
    /// The group plays from a library this user may not see.
    NoAccess,
}

/// What the server says to a member of a group over the socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GroupMessage {
    Command(GroupCommand),
    /// This client is in the group now: after making one, and after joining one.
    Joined(Group),
    /// This client is in no group any more.
    Left,
    MemberJoined(String),
    MemberLeft(String),
    State(GroupState),
    Queue(GroupQueue),
    Refused(Refusal),
}

/// Where a member is, for the server to know whom the group waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GroupReport {
    /// When this was so, by the server's clock.
    pub at: ServerTime,
    pub position: Duration,
    /// Whether the member would be playing if it did not have to wait.
    pub playing: bool,
    pub entry: QueueId,
}

fn state(state: types::GroupStateType) -> Option<GroupState> {
    match state {
        types::GroupStateType::Idle => Some(GroupState::Idle),
        types::GroupStateType::Waiting => Some(GroupState::Waiting),
        types::GroupStateType::Paused => Some(GroupState::Paused),
        types::GroupStateType::Playing => Some(GroupState::Playing),
        types::GroupStateType::Unrecognized => None,
    }
}

fn group(dto: types::GroupInfoDto) -> Option<Group> {
    Some(Group {
        id: GroupId(dto.group_id?),
        name: dto.group_name.unwrap_or_default(),
        state: dto.state.and_then(state).unwrap_or(GroupState::Idle),
        members: dto.participants,
    })
}

/// An id as the server writes it, with dashes or without. None for the id of nothing.
fn id(value: &Value) -> Option<Uuid> {
    let id = Uuid::parse_str(value.as_str()?).ok()?;
    (!id.is_nil()).then_some(id)
}

fn time(value: &Value) -> Option<ServerTime> {
    serde_json::from_value(value.clone()).ok()
}

fn position(value: &Value) -> Duration {
    from_ticks(value.as_i64().unwrap_or(0))
}

impl GroupMessage {
    /// Reads a message from the socket. `None` for a message that is not about a group, and
    /// for one this client cannot make sense of.
    pub fn read(message: &Incoming) -> Option<Self> {
        let data = &message.data;
        match message.kind.as_str() {
            "SyncPlayCommand" => {
                let order = match data.get("Command")?.as_str()? {
                    "Unpause" => GroupOrder::Play,
                    "Pause" => GroupOrder::Pause,
                    "Seek" => GroupOrder::Seek,
                    "Stop" => GroupOrder::Stop,
                    _ => return None,
                };
                Some(Self::Command(GroupCommand {
                    order,
                    entry: data
                        .get("PlaylistItemId")
                        .and_then(id)
                        .map(QueueId::from_uuid),
                    at: time(data.get("When")?)?,
                    position: position(data.get("PositionTicks")?),
                }))
            }
            "SyncPlayGroupUpdate" => {
                let said = data.get("Data")?;
                let name = || Some(said.as_str()?.to_owned());
                match data.get("Type")?.as_str()? {
                    "GroupJoined" => {
                        let dto = serde_json::from_value(said.clone()).ok()?;
                        group(dto).map(Self::Joined)
                    }
                    "GroupLeft" => Some(Self::Left),
                    "UserJoined" => name().map(Self::MemberJoined),
                    "UserLeft" => name().map(Self::MemberLeft),
                    "StateUpdate" => {
                        let dto = serde_json::from_value(said.get("State")?.clone()).ok()?;
                        state(dto).map(Self::State)
                    }
                    "PlayQueue" => {
                        let entry = |entry: &Value| {
                            let queue = id(entry.get("PlaylistItemId")?)?;
                            let item = id(entry.get("ItemId")?)?;
                            Some((QueueId::from_uuid(queue), item_id(item)))
                        };
                        let entries: Vec<_> = said
                            .get("Playlist")?
                            .as_array()?
                            .iter()
                            .filter_map(entry)
                            .collect();
                        let playing = said.get("PlayingItemIndex").and_then(Value::as_u64);
                        let playing = playing.and_then(|index| usize::try_from(index).ok());
                        let word = |name: &str| said.get(name).and_then(Value::as_str);
                        let listed = ["Queue", "QueueNext", "MoveItem", "RemoveItems"];
                        let listed = listed.into_iter().chain(["RepeatMode", "ShuffleMode"]);
                        let reason = word("Reason").unwrap_or_default();
                        Some(Self::Queue(GroupQueue {
                            playing: playing.filter(|index| *index < entries.len()),
                            entries,
                            position: position(said.get("StartPositionTicks")?),
                            is_playing: said.get("IsPlaying").and_then(Value::as_bool)?,
                            as_of: time(said.get("LastUpdate")?)?,
                            anew: !listed.into_iter().any(|only| only == reason),
                            shuffled: word("ShuffleMode") == Some("Shuffle"),
                            repeat: match word("RepeatMode") {
                                Some("RepeatOne") => GroupRepeat::One,
                                Some("RepeatAll") => GroupRepeat::All,
                                _ => GroupRepeat::Off,
                            },
                        }))
                    }
                    "NotInGroup" => Some(Self::Refused(Refusal::NotInGroup)),
                    "GroupDoesNotExist" => Some(Self::Refused(Refusal::GroupGone)),
                    "LibraryAccessDenied" => Some(Self::Refused(Refusal::NoAccess)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

impl Jellyfin {
    /// The groups this user may join.
    pub async fn groups(&self) -> Result<Vec<Group>> {
        let answer = self.api.sync_play_get_groups().send().await?.into_inner();
        Ok(answer.into_iter().filter_map(group).collect())
    }

    /// Makes a group and puts this client into it. The group itself comes over the socket,
    /// as it does to somebody who joins ([`GroupMessage::Joined`]).
    pub async fn new_group(&self, name: &str) -> Result<()> {
        let name = name.parse().map_err(|_| Error::invalid("a group's name"))?;
        let body = types::NewGroupRequestDto {
            group_name: Some(name),
        };
        match self.api.sync_play_create_group().body(body).send().await {
            Ok(_) => Ok(()),
            Err(error) => match Error::from(error) {
                // Made, and nothing said about it: the spec allows that too.
                Error::Status(204) => Ok(()),
                error => Err(error),
            },
        }
    }

    pub async fn join_group(&self, group: GroupId) -> Result<()> {
        let body = types::JoinGroupRequestDto {
            group_id: Some(group.0),
        };
        self.api.sync_play_join_group().body(body).send().await?;
        Ok(())
    }

    pub async fn leave_group(&self) -> Result<()> {
        self.api.sync_play_leave_group().send().await?;
        Ok(())
    }

    /// Says whether this member watches what the group plays. Where it does not, the
    /// group does not wait for it to be ready, as it otherwise would for ever.
    pub async fn group_follow(&self, watches: bool) -> Result<()> {
        let body = types::IgnoreWaitRequestDto {
            ignore_wait: Some(!watches),
        };
        self.api
            .sync_play_set_ignore_wait()
            .body(body)
            .send()
            .await?;
        Ok(())
    }

    /// Has the group play `items`, beginning with the one at `start`, from `position` in it.
    /// The queue comes back to every member, this one too, with the server's ids for its
    /// entries ([`GroupMessage::Queue`]).
    pub async fn group_play(
        &self,
        items: &[ItemId],
        start: usize,
        position: Duration,
    ) -> Result<()> {
        let body = types::PlayRequestDto {
            playing_queue: items.iter().map(parse_id).collect::<Result<_>>()?,
            playing_item_position: Some(i32::try_from(start).unwrap_or(0)),
            start_position_ticks: Some(to_ticks(position)),
        };
        self.api.sync_play_set_new_queue().body(body).send().await?;
        Ok(())
    }

    /// Adds `items` to what the group plays through: after what it plays now (`next`), or
    /// at the end. The queue comes back to every member, and what plays plays on.
    pub async fn group_add(&self, items: &[ItemId], next: bool) -> Result<()> {
        let mode = if next {
            types::GroupQueueMode::QueueNext
        } else {
            types::GroupQueueMode::Queue
        };
        let body = types::QueueRequestDto {
            item_ids: items.iter().map(parse_id).collect::<Result<_>>()?,
            mode: Some(mode),
        };
        self.api.sync_play_queue().body(body).send().await?;
        Ok(())
    }

    /// Has the server draw an order for what the group plays through, what plays first,
    /// or puts it back in the order things were added in.
    pub async fn group_shuffle(&self, shuffled: bool) -> Result<()> {
        let mode = if shuffled {
            types::GroupShuffleMode::Shuffle
        } else {
            types::GroupShuffleMode::Sorted
        };
        let body = types::SetShuffleModeRequestDto { mode: Some(mode) };
        self.api
            .sync_play_set_shuffle_mode()
            .body(body)
            .send()
            .await?;
        Ok(())
    }

    /// Says how the group goes on at the end of what it plays.
    pub async fn group_repeat(&self, repeat: GroupRepeat) -> Result<()> {
        let mode = match repeat {
            GroupRepeat::Off => types::GroupRepeatMode::RepeatNone,
            GroupRepeat::One => types::GroupRepeatMode::RepeatOne,
            GroupRepeat::All => types::GroupRepeatMode::RepeatAll,
        };
        let body = types::SetRepeatModeRequestDto { mode: Some(mode) };
        self.api
            .sync_play_set_repeat_mode()
            .body(body)
            .send()
            .await?;
        Ok(())
    }

    /// Asks for the group to play on. The server answers every member with when.
    pub async fn group_unpause(&self) -> Result<()> {
        self.api.sync_play_unpause().send().await?;
        Ok(())
    }

    pub async fn group_pause(&self) -> Result<()> {
        self.api.sync_play_pause().send().await?;
        Ok(())
    }

    pub async fn group_stop(&self) -> Result<()> {
        self.api.sync_play_stop().send().await?;
        Ok(())
    }

    pub async fn group_seek(&self, position: Duration) -> Result<()> {
        let body = types::SeekRequestDto {
            position_ticks: Some(to_ticks(position)),
        };
        self.api.sync_play_seek().body(body).send().await?;
        Ok(())
    }

    /// Says this member has to wait for data: the server holds the others back.
    pub async fn group_waiting(&self, report: GroupReport) -> Result<()> {
        let body = types::BufferRequestDto {
            when: Some(report.at),
            position_ticks: Some(to_ticks(report.position)),
            is_playing: Some(report.playing),
            playlist_item_id: Some(report.entry.as_uuid()),
        };
        self.api.sync_play_buffering().body(body).send().await?;
        Ok(())
    }

    /// Says this member can play from where it is. Once all have said so, the server tells
    /// them when.
    pub async fn group_ready(&self, report: GroupReport) -> Result<()> {
        let body = types::ReadyRequestDto {
            when: Some(report.at),
            position_ticks: Some(to_ticks(report.position)),
            is_playing: Some(report.playing),
            playlist_item_id: Some(report.entry.as_uuid()),
        };
        self.api.sync_play_ready().body(body).send().await?;
        Ok(())
    }

    /// Says how long a message takes to get here, which the server allows for when it picks
    /// the moment for all to play.
    pub async fn group_ping(&self, round_trip: Duration) -> Result<()> {
        let body = types::PingRequestDto {
            ping: Some(i64::try_from(round_trip.as_millis()).unwrap_or(i64::MAX)),
        };
        self.api.sync_play_ping().body(body).send().await?;
        Ok(())
    }

    /// Asks for what comes after `entry`, which is the one the group is at: the server takes
    /// no notice once the group has moved on, so every member can ask when its own ends.
    pub async fn group_next(&self, entry: QueueId) -> Result<()> {
        let body = types::NextItemRequestDto {
            playlist_item_id: Some(entry.as_uuid()),
        };
        self.api.sync_play_next_item().body(body).send().await?;
        Ok(())
    }

    pub async fn group_previous(&self, entry: QueueId) -> Result<()> {
        let body = types::PreviousItemRequestDto {
            playlist_item_id: Some(entry.as_uuid()),
        };
        self.api.sync_play_previous_item().body(body).send().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(kind: &str, data: Value) -> Option<GroupMessage> {
        GroupMessage::read(&Incoming {
            kind: kind.to_owned(),
            data,
        })
    }

    fn at(text: &str) -> ServerTime {
        text.parse().unwrap()
    }

    const GROUP: &str = "bbce4ffe68a44c2daf3636c4dcaeb9cc";

    // What a 12.4.0 server sent, with other names.
    #[test]
    fn what_all_do_at_one_moment_is_read() {
        let command = |order: &str, entry: &str| {
            json!({
                "GroupId": GROUP,
                "PlaylistItemId": entry,
                "When": "2026-12-25T15:57:11.6147414Z",
                "PositionTicks": 30_000_000,
                "Command": order,
                "EmittedAt": "2026-12-25T15:57:11.1148049Z",
            })
        };
        let entry = "735abfaf6229421b881d266df20e2327";
        let read_as = |order: &str| match read("SyncPlayCommand", command(order, entry)) {
            Some(GroupMessage::Command(command)) => command,
            other => panic!("{other:?}"),
        };
        let play = read_as("Unpause");
        assert_eq!(play.order, GroupOrder::Play);
        assert_eq!(play.position, Duration::from_secs(3));
        assert_eq!(play.at, at("2026-12-25T15:57:11.6147414Z"));
        let entry = Uuid::parse_str(entry).unwrap();
        assert_eq!(play.entry, Some(QueueId::from_uuid(entry)));
        assert_eq!(read_as("Pause").order, GroupOrder::Pause);
        assert_eq!(read_as("Seek").order, GroupOrder::Seek);
        assert_eq!(read_as("Stop").order, GroupOrder::Stop);
        // The first thing a group says, before anything was picked, is about no entry.
        let none = command("Stop", "00000000000000000000000000000000");
        match read("SyncPlayCommand", none) {
            Some(GroupMessage::Command(command)) => assert_eq!(command.entry, None),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            read(
                "SyncPlayCommand",
                command("Dance", entry.to_string().as_str())
            ),
            None
        );
    }

    #[test]
    fn who_comes_and_goes_is_read() {
        let update = |kind: &str, said: Value| {
            read(
                "SyncPlayGroupUpdate",
                json!({ "GroupId": GROUP, "Type": kind, "Data": said }),
            )
        };
        let joined = update(
            "GroupJoined",
            json!({
                "GroupId": GROUP,
                "GroupName": "Friday",
                "State": "Idle",
                "Participants": ["ada", "bo"],
                "LastUpdatedAt": "2026-12-25T15:57:09.7142485Z",
            }),
        );
        let Some(GroupMessage::Joined(group)) = joined else {
            panic!("{joined:?}");
        };
        assert_eq!(group.id, GroupId(Uuid::parse_str(GROUP).unwrap()));
        assert_eq!(
            (group.name.as_str(), group.state),
            ("Friday", GroupState::Idle)
        );
        assert_eq!(group.members, ["ada", "bo"]);
        assert_eq!(
            update("UserJoined", json!("bo")),
            Some(GroupMessage::MemberJoined("bo".to_owned()))
        );
        assert_eq!(
            update("UserLeft", json!("bo")),
            Some(GroupMessage::MemberLeft("bo".to_owned()))
        );
        // The group's id comes with dashes here, and is not needed.
        let left = update("GroupLeft", json!("bbce4ffe-68a4-4c2d-af36-36c4dcaeb9cc"));
        assert_eq!(left, Some(GroupMessage::Left));
        assert_eq!(
            update(
                "StateUpdate",
                json!({ "State": "Waiting", "Reason": "Buffer" })
            ),
            Some(GroupMessage::State(GroupState::Waiting))
        );
        assert_eq!(
            update("NotInGroup", json!("")),
            Some(GroupMessage::Refused(Refusal::NotInGroup))
        );
        assert_eq!(
            update("GroupDoesNotExist", json!("")),
            Some(GroupMessage::Refused(Refusal::GroupGone))
        );
        assert_eq!(
            update("LibraryAccessDenied", json!("")),
            Some(GroupMessage::Refused(Refusal::NoAccess))
        );
        assert_eq!(update("SomethingNew", json!("")), None);
        assert_eq!(read("UserDataChanged", json!({})), None);
    }

    #[test]
    fn what_the_group_plays_is_read() {
        let queue = read(
            "SyncPlayGroupUpdate",
            json!({
                "GroupId": GROUP,
                "Type": "PlayQueue",
                "Data": {
                    "Reason": "NextItem",
                    "LastUpdate": "2026-12-25T15:57:19.4781815Z",
                    "Playlist": [
                        { "ItemId": "97b7a613d37e27dd2e2cf974511238b0",
                          "PlaylistItemId": "735abfaf6229421b881d266df20e2327" },
                        { "ItemId": "477e6fd2a64a119b1b35804f66d8fe71",
                          "PlaylistItemId": "a75a86517b9b4766a53babb5e564adeb" },
                    ],
                    "PlayingItemIndex": 1,
                    "StartPositionTicks": 45_000_000,
                    "IsPlaying": true,
                    "ShuffleMode": "Sorted",
                    "RepeatMode": "RepeatNone",
                },
            }),
        );
        let Some(GroupMessage::Queue(queue)) = queue else {
            panic!("{queue:?}");
        };
        assert_eq!(queue.entries.len(), 2);
        let second = Uuid::parse_str("a75a86517b9b4766a53babb5e564adeb").unwrap();
        assert_eq!(queue.entries[1].0, QueueId::from_uuid(second));
        assert_eq!(
            queue.entries[1].1,
            ItemId::from("477e6fd2a64a119b1b35804f66d8fe71")
        );
        assert_eq!(queue.playing, Some(1));
        assert_eq!(queue.position, Duration::from_millis(4500));
        assert!(queue.is_playing);
        assert_eq!(queue.as_of, at("2026-12-25T15:57:19.4781815Z"));
        // The group went on to it: it starts, in the order things were added, once.
        assert!(queue.anew && !queue.shuffled);
        assert_eq!(queue.repeat, GroupRepeat::Off);
    }
}
