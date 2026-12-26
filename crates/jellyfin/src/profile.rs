//! The device profile: what this client tells the server the player can take.
//!
//! Built from what the player reports ([`PlayerCapabilities`]), never from assumptions about a
//! particular player. Video and audio are separate sections.
//!
//! The spec gives the shape of a profile but not how the server reads it. That comes from the
//! server source at v12.4, mainly `MediaBrowser.Model/Dlna/StreamBuilder.cs`:
//!
//! - Lists are comma-separated and matched any-to-any, ignoring case; a missing container or
//!   codec in a direct play profile matches everything (`Extensions/ContainerHelper.cs`).
//! - Names are ffprobe's, with a few rewrites by the server: Matroska is `mkv`, MPEG-TS is `ts`,
//!   MP4 and MOV are the same list (`Probing/ProbeResultNormalizer.cs`).
//! - Converted video is HLS with `ts` or `mp4` segments. When a listed codec is the source's,
//!   the server passes that stream through instead of re-encoding it.
//!
//! Checked against a real 12.4.0 server (`tests/live.rs`): `mp4`, `mkv`, `ts`, `h264`, `hevc`
//! and `aac`. The other names follow the same rules but have not met a real file yet.

use domain::{
    AudioCodec, Container, PlayerCapabilities, SubtitleDelivery, SubtitleFormat, VideoCodec,
};
use jellyfin_api::types;

/// Sent as the limit when the user has set none. Without any limit the server falls back to a
/// profile default of 8 Mbit/s (`MediaBrowser.Model/Dlna/DeviceProfile.cs` at v12.4) and converts
/// anything above it, as seen with a 27 Mbit/s file on 12.4.0. So "no limit" has to be said with
/// a number no file reaches.
const NO_LIMIT: i32 = 1_000_000_000;

/// How much of a video the user wants at most. What is over either part is converted down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Limit {
    /// Bits a second.
    pub bitrate: Option<u32>,
    /// How wide a picture is, in pixels: 1920 for what goes by 1080p, however high it is
    /// cut.
    pub width: Option<u32>,
}

impl From<Option<u32>> for Limit {
    /// A limit on the bits alone.
    fn from(bitrate: Option<u32>) -> Self {
        Self {
            bitrate,
            width: None,
        }
    }
}

pub(crate) fn device_profile(
    capabilities: &PlayerCapabilities,
    limit: Limit,
) -> types::DeviceProfile {
    let video = &capabilities.video;
    let audio = &capabilities.audio;

    let direct_video = video.direct.iter().map(|format| types::DirectPlayProfile {
        type_: Some(types::DlnaProfileType::Video),
        container: list(&format.containers, container),
        video_codec: list(&format.video_codecs, video_codec),
        audio_codec: list(&format.audio_codecs, audio_codec),
    });
    let direct_audio = audio.direct.iter().map(|format| types::DirectPlayProfile {
        type_: Some(types::DlnaProfileType::Audio),
        container: list(&format.containers, container),
        video_codec: None,
        audio_codec: list(&format.codecs, audio_codec),
    });

    // A picture no wider than the user wants, as the server's own web client says it: of
    // the videos that play as they are, so that a wider one is converted, and of the
    // conversions, which are then made that wide at most (seen on 12.4.0, `tests/live.rs`:
    // the file of 3840 across comes as a conversion of 1920, and the one of 1920 as it is).
    let narrow = limit.width.map(|width| types::ProfileCondition {
        condition: Some(types::ProfileConditionType::LessThanEqual),
        property: Some(types::ProfileConditionValue::Width),
        value: Some(width.to_string()),
        is_required: Some(false),
    });
    let converted_video = video
        .converted
        .iter()
        .map(|format| types::TranscodingProfile {
            type_: Some(types::DlnaProfileType::Video),
            protocol: Some(types::MediaStreamProtocol::Hls),
            context: Some(types::EncodingContext::Streaming),
            container: list(&format.containers, container),
            video_codec: list(&format.video_codecs, video_codec),
            audio_codec: list(&format.audio_codecs, audio_codec),
            conditions: narrow.clone().into_iter().collect(),
            ..Default::default()
        });
    let converted_audio = audio
        .converted
        .iter()
        .map(|format| types::TranscodingProfile {
            type_: Some(types::DlnaProfileType::Audio),
            protocol: Some(types::MediaStreamProtocol::Http),
            context: Some(types::EncodingContext::Streaming),
            container: list(&format.containers, container),
            audio_codec: list(&format.codecs, audio_codec),
            ..Default::default()
        });

    let subtitles =
        capabilities
            .subtitles
            .iter()
            .map(|(format, delivery)| types::SubtitleProfile {
                format: Some(subtitle_format(*format, *delivery).to_owned()),
                method: Some(match delivery {
                    SubtitleDelivery::Embedded => types::SubtitleDeliveryMethod::Embed,
                    SubtitleDelivery::External => types::SubtitleDeliveryMethod::External,
                }),
                ..Default::default()
            });

    // A player that plays only the first audio of a file says so as the server's own web
    // client does of a browser: by a condition on the audio of videos. Any other audio
    // stream then comes in a conversion (seen on 12.4.0: asked for the second, the server
    // answers with one, and `SecondaryAudioNotSupported` as the reason).
    let first_audio = capabilities.picks_no_tracks.then(|| types::CodecProfile {
        type_: Some(types::CodecType::VideoAudio),
        conditions: vec![types::ProfileCondition {
            condition: Some(types::ProfileConditionType::Equals),
            property: Some(types::ProfileConditionValue::IsSecondaryAudio),
            value: Some("false".to_owned()),
            is_required: Some(false),
        }],
        ..Default::default()
    });

    let no_wider = narrow.clone().map(|narrow| types::CodecProfile {
        type_: Some(types::CodecType::Video),
        conditions: vec![narrow],
        ..Default::default()
    });
    let max_bitrate = limit.bitrate.map_or(NO_LIMIT, |bitrate| {
        i32::try_from(bitrate).unwrap_or(NO_LIMIT)
    });
    types::DeviceProfile {
        max_streaming_bitrate: Some(max_bitrate),
        direct_play_profiles: direct_video.chain(direct_audio).collect(),
        transcoding_profiles: converted_video.chain(converted_audio).collect(),
        subtitle_profiles: subtitles.collect(),
        codec_profiles: first_audio.into_iter().chain(no_wider).collect(),
        ..Default::default()
    }
}

/// Comma-separated, the way the server reads lists. `None` for an empty list: "any".
fn list<T: Copy>(values: &[T], name: fn(T) -> &'static str) -> Option<String> {
    (!values.is_empty()).then(|| {
        values
            .iter()
            .map(|value| name(*value))
            .collect::<Vec<_>>()
            .join(",")
    })
}

fn container(container: Container) -> &'static str {
    match container {
        Container::Mp4 => "mp4",
        Container::Mkv => "mkv",
        Container::Webm => "webm",
        Container::Mov => "mov",
        Container::Ts => "ts",
        Container::Mp3 => "mp3",
        Container::Flac => "flac",
        Container::Ogg => "ogg",
        Container::Wav => "wav",
    }
}

fn video_codec(codec: VideoCodec) -> &'static str {
    match codec {
        VideoCodec::H264 => "h264",
        VideoCodec::Hevc => "hevc",
        VideoCodec::Av1 => "av1",
        VideoCodec::Vp9 => "vp9",
        VideoCodec::Vp8 => "vp8",
    }
}

fn audio_codec(codec: AudioCodec) -> &'static str {
    match codec {
        AudioCodec::Aac => "aac",
        AudioCodec::Mp3 => "mp3",
        AudioCodec::Opus => "opus",
        AudioCodec::Flac => "flac",
        AudioCodec::Vorbis => "vorbis",
        AudioCodec::Ac3 => "ac3",
        AudioCodec::Eac3 => "eac3",
    }
}

/// The server compares this with the codec name it stored for the track, ignoring case and
/// without aliases. For an embedded track that is ffprobe's name (`subrip`, `webvtt`); for an
/// external one it is the format of the file the server hands out (`srt`, `vtt`), into which it
/// converts other text formats. Bitmap formats are never converted.
fn subtitle_format(format: SubtitleFormat, delivery: SubtitleDelivery) -> &'static str {
    match (format, delivery) {
        (SubtitleFormat::Srt, SubtitleDelivery::Embedded) => "subrip",
        (SubtitleFormat::Srt, SubtitleDelivery::External) => "srt",
        (SubtitleFormat::Vtt, SubtitleDelivery::Embedded) => "webvtt",
        (SubtitleFormat::Vtt, SubtitleDelivery::External) => "vtt",
        (SubtitleFormat::Ass, _) => "ass",
        (SubtitleFormat::Ssa, _) => "ssa",
        (SubtitleFormat::Pgs, _) => "pgssub",
        (SubtitleFormat::VobSub, _) => "dvdsub",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{AudioCapabilities, AudioFormat, VideoCapabilities, VideoFormat};
    use serde_json::{Value, json};

    fn profile(capabilities: &PlayerCapabilities, max_bitrate: Option<u32>) -> Value {
        serde_json::to_value(device_profile(capabilities, max_bitrate.into())).unwrap()
    }

    /// A player like mpv: plays anything as it is, can take HLS if the server insists.
    fn plays_anything() -> PlayerCapabilities {
        PlayerCapabilities {
            video: VideoCapabilities {
                direct: vec![VideoFormat::default()],
                converted: Some(VideoFormat {
                    containers: vec![Container::Ts],
                    video_codecs: vec![VideoCodec::Hevc, VideoCodec::H264],
                    audio_codecs: vec![AudioCodec::Aac, AudioCodec::Ac3],
                }),
            },
            audio: AudioCapabilities {
                direct: vec![AudioFormat::default()],
                converted: Some(AudioFormat {
                    containers: vec![Container::Mp3],
                    codecs: vec![AudioCodec::Mp3],
                }),
            },
            subtitles: vec![
                (SubtitleFormat::Srt, SubtitleDelivery::Embedded),
                (SubtitleFormat::Srt, SubtitleDelivery::External),
                (SubtitleFormat::Pgs, SubtitleDelivery::Embedded),
            ],
            picks_no_tracks: false,
        }
    }

    #[test]
    fn a_player_that_can_play_nothing_gets_an_empty_profile() {
        let profile = profile(&PlayerCapabilities::default(), None);
        for list in [
            "DirectPlayProfiles",
            "TranscodingProfiles",
            "SubtitleProfiles",
        ] {
            assert!(
                profile.get(list).is_none_or(|value| value == &json!([])),
                "{list}: {profile}"
            );
        }
    }

    #[test]
    fn any_is_said_by_leaving_the_field_out() {
        let profile = profile(&plays_anything(), None);
        assert_eq!(
            profile["DirectPlayProfiles"],
            json!([{ "Type": "Video" }, { "Type": "Audio" }])
        );
    }

    #[test]
    fn video_and_audio_are_separate_sections() {
        let capabilities = PlayerCapabilities {
            video: VideoCapabilities {
                direct: vec![
                    VideoFormat {
                        containers: vec![Container::Mp4, Container::Mov],
                        video_codecs: vec![VideoCodec::H264],
                        audio_codecs: vec![AudioCodec::Aac, AudioCodec::Mp3],
                    },
                    VideoFormat {
                        containers: vec![Container::Webm],
                        video_codecs: vec![VideoCodec::Vp9, VideoCodec::Av1],
                        audio_codecs: vec![AudioCodec::Opus, AudioCodec::Vorbis],
                    },
                ],
                converted: None,
            },
            audio: AudioCapabilities {
                direct: vec![AudioFormat {
                    containers: vec![Container::Flac],
                    codecs: vec![AudioCodec::Flac],
                }],
                converted: None,
            },
            subtitles: vec![],
            picks_no_tracks: false,
        };
        assert_eq!(
            profile(&capabilities, None)["DirectPlayProfiles"],
            json!([
                { "Type": "Video", "Container": "mp4,mov", "VideoCodec": "h264", "AudioCodec": "aac,mp3" },
                { "Type": "Video", "Container": "webm", "VideoCodec": "vp9,av1", "AudioCodec": "opus,vorbis" },
                { "Type": "Audio", "Container": "flac", "AudioCodec": "flac" },
            ])
        );
    }

    #[test]
    fn converted_video_is_asked_for_as_hls_and_audio_as_a_plain_stream() {
        let profiles = profile(&plays_anything(), None)["TranscodingProfiles"].clone();
        let profiles = profiles.as_array().unwrap();
        assert_eq!(profiles.len(), 2);

        let video = &profiles[0];
        assert_eq!(video["Type"], "Video");
        assert_eq!(video["Protocol"], "hls");
        assert_eq!(video["Context"], "Streaming");
        assert_eq!(video["Container"], "ts");
        // In order of preference.
        assert_eq!(video["VideoCodec"], "hevc,h264");
        assert_eq!(video["AudioCodec"], "aac,ac3");

        let audio = &profiles[1];
        assert_eq!(audio["Type"], "Audio");
        assert_eq!(audio["Protocol"], "http");
        assert_eq!(audio["Container"], "mp3");
        assert_eq!(audio["AudioCodec"], "mp3");
        assert_eq!(audio.get("VideoCodec"), None);
    }

    #[test]
    fn subtitles_name_their_format_and_how_they_arrive() {
        assert_eq!(
            profile(&plays_anything(), None)["SubtitleProfiles"],
            json!([
                // Inside a file the track goes by ffprobe's name; as a file of its own, by the
                // format the server hands out.
                { "Format": "subrip", "Method": "Embed" },
                { "Format": "srt", "Method": "External" },
                { "Format": "pgssub", "Method": "Embed" },
            ])
        );
    }

    #[test]
    fn a_player_that_picks_no_tracks_says_it_plays_only_the_first_audio() {
        assert_eq!(profile(&plays_anything(), None).get("CodecProfiles"), None);
        let fixed = PlayerCapabilities {
            picks_no_tracks: true,
            ..plays_anything()
        };
        assert_eq!(
            profile(&fixed, None)["CodecProfiles"],
            json!([{
                "Type": "VideoAudio",
                "Conditions": [{
                    "Condition": "Equals",
                    "Property": "IsSecondaryAudio",
                    "Value": "false",
                    "IsRequired": false,
                }],
            }])
        );
    }

    #[test]
    fn a_limit_is_always_sent_because_the_server_has_its_own_otherwise() {
        assert_eq!(
            profile(&plays_anything(), Some(8_000_000))["MaxStreamingBitrate"],
            8_000_000
        );
        assert_eq!(
            profile(&plays_anything(), None)["MaxStreamingBitrate"],
            1_000_000_000
        );
    }

    #[test]
    fn a_picture_no_wider_than_wanted_is_said_of_files_and_of_conversions() {
        let limit = Limit {
            bitrate: Some(40_000_000),
            width: Some(1920),
        };
        let profile = serde_json::to_value(device_profile(&plays_anything(), limit)).unwrap();
        let no_wider = json!([{
            "Condition": "LessThanEqual",
            "Property": "Width",
            "Value": "1920",
            "IsRequired": false,
        }]);
        assert_eq!(profile["MaxStreamingBitrate"], 40_000_000);
        let of_files = profile["CodecProfiles"].as_array().unwrap();
        assert_eq!(of_files.len(), 1);
        assert_eq!(of_files[0]["Type"], "Video");
        assert_eq!(of_files[0]["Conditions"], no_wider);
        for converted in profile["TranscodingProfiles"].as_array().unwrap() {
            let video = converted["Type"] == "Video";
            assert_eq!(converted["Conditions"] == no_wider, video, "{converted}");
        }
        // With no width wanted nothing is said of it.
        let unlimited = serde_json::to_value(device_profile(&plays_anything(), None.into()));
        assert!(!unlimited.unwrap().to_string().contains("Width"));
    }
}
