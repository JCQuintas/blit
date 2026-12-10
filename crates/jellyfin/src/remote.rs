//! Being controlled from another client: telling the server that this one can be, and reading
//! what it is asked to do.
//!
//! What is asked arrives on the socket as `Playstate`, `GeneralCommand` and `Play` messages.
//! The spec has the shapes of their `Data` (`PlaystateRequest`, `GeneralCommand`,
//! `PlayRequest`); how a 12.4.0 server fills them was read off its socket (`tests/live.rs`).

use crate::{Jellyfin, Result, socket::Incoming};
use domain::ItemId;
use jellyfin_api::types;
use serde_json::Value;
use std::time::Duration;
use uuid::Uuid;

/// Where in the queue items that another client sends are to go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayOrder {
    /// Instead of what plays.
    Now,
    /// Right after what plays.
    Next,
    /// After everything queued.
    Last,
}

/// What another client asks of this one.
#[derive(Clone, Debug, PartialEq)]
pub enum RemoteCommand {
    Pause,
    Unpause,
    TogglePause,
    Stop,
    Seek(Duration),
    Next,
    Previous,
    /// A step back or on, as far as a step goes here.
    Rewind,
    FastForward,
    /// A key of the remote that another client shows.
    Key(RemoteKey),
    /// Text to type where the user is, as into a search: no more than [`TYPED_AT_MOST`]
    /// characters, none of them a control character.
    Type(String),
    /// Something to tell whoever sits before this client: [`MESSAGE_AT_MOST`] characters
    /// at most in all, on one line each. `shown_for` is how long the sender wants it up.
    Message {
        header: String,
        text: String,
        shown_for: Option<Duration>,
    },
    /// From 0 to 100.
    SetVolume(u8),
    VolumeUp,
    VolumeDown,
    Mute,
    Unmute,
    ToggleMute,
    ToggleFullscreen,
    /// The audio stream to switch to, by the server's number for it.
    SetAudioStream(i32),
    /// The subtitles to switch to, by the server's number; `None` for no subtitles.
    SetSubtitleStream(Option<i32>),
    Play {
        items: Vec<ItemId>,
        /// Which of `items` to start with.
        first: usize,
        /// Where in that item to start.
        start: Duration,
        order: PlayOrder,
    },
}

/// The keys of the remote another client shows, for moving about without touching this one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemoteKey {
    Up,
    Down,
    Left,
    Right,
    Select,
    Back,
    PageUp,
    PageDown,
    /// To where something can be searched for.
    Search,
    /// To what else there is to do where the user is.
    Menu,
}

/// How much text is taken from another client to type or to show. What comes from outside
/// is not trusted to be short.
pub const TYPED_AT_MOST: usize = 200;
pub const MESSAGE_AT_MOST: usize = 500;

/// The general commands this client takes, which is what the server is told and what other
/// clients then offer. Keep it in step with [`RemoteCommand::read`].
const GENERAL_COMMANDS: [types::GeneralCommandType; 21] = [
    types::GeneralCommandType::VolumeUp,
    types::GeneralCommandType::VolumeDown,
    types::GeneralCommandType::Mute,
    types::GeneralCommandType::Unmute,
    types::GeneralCommandType::ToggleMute,
    types::GeneralCommandType::SetVolume,
    types::GeneralCommandType::ToggleFullscreen,
    types::GeneralCommandType::SetAudioStreamIndex,
    types::GeneralCommandType::SetSubtitleStreamIndex,
    types::GeneralCommandType::MoveUp,
    types::GeneralCommandType::MoveDown,
    types::GeneralCommandType::MoveLeft,
    types::GeneralCommandType::MoveRight,
    types::GeneralCommandType::Select,
    types::GeneralCommandType::Back,
    types::GeneralCommandType::PageUp,
    types::GeneralCommandType::PageDown,
    types::GeneralCommandType::GoToSearch,
    types::GeneralCommandType::ToggleContextMenu,
    types::GeneralCommandType::SendString,
    types::GeneralCommandType::DisplayMessage,
];

impl RemoteCommand {
    /// Reads a message from the socket. `None` for a message that is not a command, and for a
    /// command this client does not take or cannot make sense of.
    pub fn read(message: &Incoming) -> Option<Self> {
        let data = &message.data;
        let text = |name: &str| data.get(name).and_then(Value::as_str);
        let ticks = |name: &str| {
            let ticks = data.get(name).and_then(Value::as_u64).unwrap_or(0);
            Duration::from_nanos(ticks.saturating_mul(100))
        };
        // Arguments are texts; a number is taken too.
        let number = |name: &str| match data.get("Arguments")?.get(name)? {
            Value::String(number) => number.trim().parse::<f64>().ok(),
            number => number.as_f64(),
        };
        // A text among the arguments, on one line, cut to `at_most` characters.
        let argument = |name: &str, at_most: usize| {
            let text = data.get("Arguments")?.get(name)?.as_str()?;
            let kept = text.chars().map(|c| if c.is_control() { ' ' } else { c });
            Some(kept.take(at_most).collect::<String>().trim().to_owned())
        };
        // A stream's number, whole and small; the server says -1 for none.
        let stream = || {
            let stream = number("Index")?;
            (stream.fract() == 0. && (-1. ..1e6).contains(&stream)).then_some(stream as i32)
        };
        match message.kind.as_str() {
            "Playstate" => match text("Command")? {
                "Pause" => Some(Self::Pause),
                "Unpause" => Some(Self::Unpause),
                "PlayPause" => Some(Self::TogglePause),
                "Stop" => Some(Self::Stop),
                "NextTrack" => Some(Self::Next),
                "PreviousTrack" => Some(Self::Previous),
                "Seek" => Some(Self::Seek(ticks("SeekPositionTicks"))),
                "Rewind" => Some(Self::Rewind),
                "FastForward" => Some(Self::FastForward),
                _ => None,
            },
            "GeneralCommand" => match text("Name")? {
                "VolumeUp" => Some(Self::VolumeUp),
                "VolumeDown" => Some(Self::VolumeDown),
                "Mute" => Some(Self::Mute),
                "Unmute" => Some(Self::Unmute),
                "ToggleMute" => Some(Self::ToggleMute),
                "ToggleFullscreen" => Some(Self::ToggleFullscreen),
                "MoveUp" => Some(Self::Key(RemoteKey::Up)),
                "MoveDown" => Some(Self::Key(RemoteKey::Down)),
                "MoveLeft" => Some(Self::Key(RemoteKey::Left)),
                "MoveRight" => Some(Self::Key(RemoteKey::Right)),
                "Select" => Some(Self::Key(RemoteKey::Select)),
                "Back" => Some(Self::Key(RemoteKey::Back)),
                "PageUp" => Some(Self::Key(RemoteKey::PageUp)),
                "PageDown" => Some(Self::Key(RemoteKey::PageDown)),
                "GoToSearch" => Some(Self::Key(RemoteKey::Search)),
                "ToggleContextMenu" => Some(Self::Key(RemoteKey::Menu)),
                "SendString" => argument("String", TYPED_AT_MOST)
                    .filter(|text| !text.is_empty())
                    .map(Self::Type),
                "DisplayMessage" => {
                    let header = argument("Header", MESSAGE_AT_MOST).unwrap_or_default();
                    let left = MESSAGE_AT_MOST - header.chars().count();
                    let text = argument("Text", left).unwrap_or_default();
                    let shown_for = number("TimeoutMs")
                        .filter(|time| time.is_finite() && *time >= 1.)
                        .map(|time| Duration::from_millis(time.min(3.6e6) as u64));
                    (!header.is_empty() || !text.is_empty()).then_some(Self::Message {
                        header,
                        text,
                        shown_for,
                    })
                }
                "SetAudioStreamIndex" => stream().filter(|at| *at >= 0).map(Self::SetAudioStream),
                "SetSubtitleStreamIndex" => {
                    stream().map(|at| Self::SetSubtitleStream((at >= 0).then_some(at)))
                }
                "SetVolume" => {
                    let volume = number("Volume")?;
                    volume
                        .is_finite()
                        .then(|| Self::SetVolume(volume.clamp(0., 100.).round() as u8))
                }
                _ => None,
            },
            "Play" => {
                let order = match text("PlayCommand") {
                    Some("PlayNow") | None => PlayOrder::Now,
                    Some("PlayNext") => PlayOrder::Next,
                    Some("PlayLast") => PlayOrder::Last,
                    // A mix or a shuffle is the server's to work out; not asked for yet.
                    Some(_) => return None,
                };
                // Ids come with or without hyphens; the rest of the client has them without.
                let items: Vec<ItemId> = data
                    .get("ItemIds")?
                    .as_array()?
                    .iter()
                    .filter_map(|id| Uuid::parse_str(id.as_str()?).ok())
                    .map(|id| ItemId(id.simple().to_string()))
                    .collect();
                let first = data.get("StartIndex").and_then(Value::as_u64).unwrap_or(0);
                let first = usize::try_from(first)
                    .ok()
                    .filter(|first| *first < items.len())?;
                Some(Self::Play {
                    items,
                    first,
                    start: ticks("StartPositionTicks"),
                    order,
                })
            }
            _ => None,
        }
    }
}

impl Jellyfin {
    /// Tells the server that this client plays video and can be controlled, and with which
    /// commands. Other clients offer it as something to play on only after this.
    pub async fn announce_remote_control(&self) -> Result<()> {
        self.user_id()?;
        let body = types::ClientCapabilitiesDto {
            playable_media_types: vec![types::MediaType::Video],
            supported_commands: GENERAL_COMMANDS.to_vec(),
            supports_media_control: Some(true),
            ..Default::default()
        };
        self.api.post_full_capabilities().body(body).send().await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(kind: &str, data: Value) -> Option<RemoteCommand> {
        RemoteCommand::read(&Incoming {
            kind: kind.to_owned(),
            data,
        })
    }

    #[test]
    fn playstate_commands_are_read() {
        let state = |command: &str| read("Playstate", json!({ "Command": command }));
        assert_eq!(state("Pause"), Some(RemoteCommand::Pause));
        assert_eq!(state("Unpause"), Some(RemoteCommand::Unpause));
        assert_eq!(state("PlayPause"), Some(RemoteCommand::TogglePause));
        assert_eq!(state("Stop"), Some(RemoteCommand::Stop));
        assert_eq!(state("NextTrack"), Some(RemoteCommand::Next));
        assert_eq!(state("PreviousTrack"), Some(RemoteCommand::Previous));
        // Ticks are 100 ns.
        assert_eq!(
            read(
                "Playstate",
                json!({ "Command": "Seek", "SeekPositionTicks": 900_000_000u64 })
            ),
            Some(RemoteCommand::Seek(Duration::from_secs(90)))
        );
        assert_eq!(state("Rewind"), Some(RemoteCommand::Rewind));
        assert_eq!(state("FastForward"), Some(RemoteCommand::FastForward));
        // Not understood.
        assert_eq!(state("Sing"), None);
        assert_eq!(read("Playstate", json!({})), None);
        assert_eq!(read("Playstate", Value::Null), None);
    }

    #[test]
    fn general_commands_are_read() {
        let general = |name: &str| read("GeneralCommand", json!({ "Name": name }));
        assert_eq!(general("VolumeUp"), Some(RemoteCommand::VolumeUp));
        assert_eq!(general("VolumeDown"), Some(RemoteCommand::VolumeDown));
        assert_eq!(general("Mute"), Some(RemoteCommand::Mute));
        assert_eq!(general("Unmute"), Some(RemoteCommand::Unmute));
        assert_eq!(general("ToggleMute"), Some(RemoteCommand::ToggleMute));
        assert_eq!(
            general("ToggleFullscreen"),
            Some(RemoteCommand::ToggleFullscreen)
        );
        assert_eq!(general("GoHome"), None);

        let volume = |volume: Value| {
            read(
                "GeneralCommand",
                json!({ "Name": "SetVolume", "Arguments": { "Volume": volume } }),
            )
        };
        assert_eq!(volume(json!("35")), Some(RemoteCommand::SetVolume(35)));
        assert_eq!(volume(json!(35.4)), Some(RemoteCommand::SetVolume(35)));
        assert_eq!(volume(json!("250")), Some(RemoteCommand::SetVolume(100)));
        assert_eq!(volume(json!("-3")), Some(RemoteCommand::SetVolume(0)));
        assert_eq!(volume(json!("loud")), None);
        assert_eq!(volume(json!("NaN")), None);
        assert_eq!(general("SetVolume"), None);

        // A stream by the server's number, as text or as a number; -1 is no subtitles.
        let stream = |name: &str, index: Value| {
            let data = json!({ "Name": name, "Arguments": { "Index": index } });
            read("GeneralCommand", data)
        };
        let (audio, subtitles) = ("SetAudioStreamIndex", "SetSubtitleStreamIndex");
        assert_eq!(
            stream(audio, json!("2")),
            Some(RemoteCommand::SetAudioStream(2))
        );
        assert_eq!(
            stream(audio, json!(0)),
            Some(RemoteCommand::SetAudioStream(0))
        );
        assert_eq!(stream(audio, json!("-1")), None);
        assert_eq!(stream(audio, json!("second")), None);
        assert_eq!(stream(audio, json!(1.5)), None);
        assert_eq!(general(audio), None);
        let read = |index| stream(subtitles, index);
        assert_eq!(
            read(json!("3")),
            Some(RemoteCommand::SetSubtitleStream(Some(3)))
        );
        assert_eq!(
            read(json!(-1)),
            Some(RemoteCommand::SetSubtitleStream(None))
        );
        assert_eq!(read(json!("-2")), None);
        assert_eq!(read(json!("1e9")), None);
    }

    #[test]
    fn the_keys_of_a_remote_and_what_is_typed_or_said_are_read() {
        let general = |name: &str, arguments: Value| {
            read(
                "GeneralCommand",
                json!({ "Name": name, "Arguments": arguments }),
            )
        };
        let key = |name: &str| match general(name, json!({})) {
            Some(RemoteCommand::Key(key)) => Some(key),
            _ => None,
        };
        use RemoteKey as K;
        let names = [
            "MoveUp",
            "MoveDown",
            "MoveLeft",
            "MoveRight",
            "Select",
            "Back",
        ];
        let keys = [K::Up, K::Down, K::Left, K::Right, K::Select, K::Back];
        assert_eq!(names.map(key), keys.map(Some));
        let names = ["PageUp", "PageDown", "GoToSearch", "ToggleContextMenu"];
        let keys = [K::PageUp, K::PageDown, K::Search, K::Menu];
        assert_eq!(names.map(key), keys.map(Some));

        // What is typed is one line, and not endless.
        let typed = |text: Value| general("SendString", json!({ "String": text }));
        assert_eq!(
            typed(json!("spike")),
            Some(RemoteCommand::Type("spike".into()))
        );
        assert_eq!(
            typed(json!("a\nb\u{7}")),
            Some(RemoteCommand::Type("a b".into()))
        );
        let long = match typed(json!("é".repeat(1000))) {
            Some(RemoteCommand::Type(text)) => text,
            other => panic!("{other:?}"),
        };
        assert_eq!(long.chars().count(), TYPED_AT_MOST);
        assert_eq!(typed(json!("")), None);
        assert_eq!(typed(json!(7)), None);
        assert_eq!(general("SendString", json!({})), None);

        // A message, with how long to show it if that is said.
        let said = |arguments: Value| general("DisplayMessage", arguments);
        assert_eq!(
            said(json!({ "Header": "Dinner", "Text": "In five\nminutes", "TimeoutMs": "4000" })),
            Some(RemoteCommand::Message {
                header: "Dinner".into(),
                text: "In five minutes".into(),
                shown_for: Some(Duration::from_secs(4)),
            })
        );
        assert_eq!(
            said(json!({ "Text": "Hello", "TimeoutMs": "soon" })),
            Some(RemoteCommand::Message {
                header: String::new(),
                text: "Hello".into(),
                shown_for: None,
            })
        );
        let long = said(json!({ "Header": "h".repeat(400), "Text": "t".repeat(400) }));
        let Some(RemoteCommand::Message { header, text, .. }) = long else {
            panic!("{long:?}");
        };
        assert_eq!((header.len(), text.len()), (400, 100));
        assert_eq!(said(json!({ "Header": "", "Text": " " })), None);
        assert_eq!(said(json!({})), None);
    }

    #[test]
    fn a_request_to_play_is_read() {
        let hyphenated = "0123abcd-0123-abcd-0123-abcd0123abcd";
        let plain = "89abcdef89abcdef89abcdef89abcdef";
        let play = |more: Value| {
            let mut data = json!({ "ItemIds": [hyphenated, plain] });
            data.as_object_mut()
                .unwrap()
                .extend(more.as_object().unwrap().clone());
            read("Play", data)
        };
        let items = vec![
            ItemId::from("0123abcd0123abcd0123abcd0123abcd"),
            ItemId::from(plain),
        ];
        assert_eq!(
            play(json!({ "PlayCommand": "PlayNow" })),
            Some(RemoteCommand::Play {
                items: items.clone(),
                first: 0,
                start: Duration::ZERO,
                order: PlayOrder::Now
            })
        );
        assert_eq!(
            play(
                json!({ "PlayCommand": "PlayNext", "StartIndex": 1, "StartPositionTicks": 50_000_000 })
            ),
            Some(RemoteCommand::Play {
                items,
                first: 1,
                start: Duration::from_secs(5),
                order: PlayOrder::Next
            })
        );
        assert!(matches!(
            play(json!({ "PlayCommand": "PlayLast" })),
            Some(RemoteCommand::Play {
                order: PlayOrder::Last,
                ..
            })
        ));
        // Not taken; an index past the end; nothing to play.
        assert_eq!(play(json!({ "PlayCommand": "PlayShuffle" })), None);
        assert_eq!(play(json!({ "StartIndex": 2 })), None);
        assert_eq!(read("Play", json!({ "ItemIds": [] })), None);
        assert_eq!(read("Play", json!({ "ItemIds": ["not an id"] })), None);
        assert_eq!(read("Play", json!({})), None);
    }

    #[test]
    fn other_messages_are_not_commands() {
        assert_eq!(read("UserDataChanged", json!({ "UserId": "x" })), None);
        assert_eq!(read("", Value::Null), None);
    }
}
