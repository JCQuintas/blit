//! What a browser can play. Unlike mpv it has to be asked, format by format, and answers
//! differently from one browser and one machine to the next.

use domain::{
    AudioCapabilities, AudioCodec, AudioFormat, Container, PlayerCapabilities, SubtitleDelivery,
    SubtitleFormat, VideoCapabilities, VideoCodec, VideoFormat,
};

/// Each codec as a browser is asked about it: an ordinary profile and level of it, which is
/// what says whether the codec is there at all. In the order a server should prefer them when
/// it has to convert: the cheap and universal ones lead.
const VIDEO: [(VideoCodec, &str); 5] = [
    (VideoCodec::H264, "avc1.640028"),
    (VideoCodec::Hevc, "hvc1.1.6.L120.90"),
    (VideoCodec::Av1, "av01.0.08M.08"),
    (VideoCodec::Vp9, "vp09.00.40.08"),
    (VideoCodec::Vp8, "vp8"),
];
const AUDIO: [(AudioCodec, &str); 7] = [
    (AudioCodec::Aac, "mp4a.40.2"),
    (AudioCodec::Ac3, "ac-3"),
    (AudioCodec::Eac3, "ec-3"),
    (AudioCodec::Opus, "opus"),
    (AudioCodec::Flac, "flac"),
    (AudioCodec::Mp3, "mp3"),
    (AudioCodec::Vorbis, "vorbis"),
];

/// The codecs of `all` that `asked` says yes to inside `kind` of file.
fn taken<C: Copy>(all: &[(C, &str)], kind: &str, asked: &dyn Fn(&str) -> bool) -> Vec<C> {
    all.iter()
        .filter(|(_, name)| asked(&format!("{kind}; codecs=\"{name}\"")))
        .map(|(codec, _)| *codec)
        .collect()
}

/// A kind of video file with what the browser takes inside it. `None` when that is nothing:
/// an empty list would say "anything".
fn family(container: Container, kind: &str, asked: &dyn Fn(&str) -> bool) -> Option<VideoFormat> {
    let (video_codecs, audio_codecs) = (taken(&VIDEO, kind, asked), taken(&AUDIO, kind, asked));
    (!video_codecs.is_empty() && !audio_codecs.is_empty()).then_some(VideoFormat {
        containers: vec![container],
        video_codecs,
        audio_codecs,
    })
}

/// What the browser's answers come to. `plays` is the media element's answer for a kind of
/// file and its codecs (`canPlayType`). `streams` is the answer of whatever plays converted
/// video, which comes as HLS: the element itself where the browser reads playlists, or else
/// what hls.js feeds (`MediaSource.isTypeSupported`); `None` where there is neither.
pub fn capabilities(
    plays: &dyn Fn(&str) -> bool,
    streams: Option<&dyn Fn(&str) -> bool>,
) -> PlayerCapabilities {
    let direct = [
        (Container::Mp4, "video/mp4"),
        (Container::Webm, "video/webm"),
    ]
    .into_iter()
    .filter_map(|(container, kind)| family(container, kind, plays))
    .collect();
    let music = |container, kind: &str, codecs: &[AudioCodec]| {
        let codecs: Vec<AudioCodec> = AUDIO
            .iter()
            .filter(|(codec, name)| {
                codecs.contains(codec) && plays(&format!("{kind}; codecs=\"{name}\""))
            })
            .map(|(codec, _)| *codec)
            .collect();
        (!codecs.is_empty()).then_some(AudioFormat {
            containers: vec![container],
            codecs,
        })
    };
    PlayerCapabilities {
        video: VideoCapabilities {
            direct,
            // Segments in MP4: every browser that plays HLS at all takes those.
            converted: streams.and_then(|asked| family(Container::Mp4, "video/mp4", asked)),
        },
        audio: AudioCapabilities {
            direct: [
                music(Container::Mp3, "audio/mpeg", &[AudioCodec::Mp3]),
                music(Container::Flac, "audio/flac", &[AudioCodec::Flac]),
                music(Container::Mp4, "audio/mp4", &[AudioCodec::Aac]),
                music(
                    Container::Ogg,
                    "audio/ogg",
                    &[AudioCodec::Opus, AudioCodec::Vorbis],
                ),
            ]
            .into_iter()
            .flatten()
            .collect(),
            // ponytail: no converted audio, as with mpv, until music is built.
            converted: None,
        },
        // A browser shows no subtitles from inside a file. It shows WebVTT that comes as a file
        // of its own, which a server makes of any subtitles that are text.
        subtitles: vec![(SubtitleFormat::Vtt, SubtitleDelivery::External)],
        // Nor is it the page's to say which audio of a file plays: the first does.
        // ponytail: Safari could be told, by `audioTracks`. One way for every browser until
        // somebody minds the conversion.
        picks_no_tracks: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_browser_is_said_to_take_only_what_it_says_yes_to() {
        // Much as a Chromium without licensed codecs answers.
        let plays = |asked: &str| {
            ["video/webm; codecs=\"vp09", "video/webm; codecs=\"opus"]
                .iter()
                .any(|yes| asked.starts_with(yes))
        };
        let said = capabilities(&plays, None);
        assert_eq!(
            said.video.direct,
            [VideoFormat {
                containers: vec![Container::Webm],
                video_codecs: vec![VideoCodec::Vp9],
                audio_codecs: vec![AudioCodec::Opus],
            }]
        );
        // No HLS, so nothing converted; and nothing is ever "anything".
        assert_eq!(said.video.converted, None);
        assert_eq!(said.audio.direct, []);
        assert_eq!(
            said.subtitles,
            [(SubtitleFormat::Vtt, SubtitleDelivery::External)]
        );
        assert!(said.picks_no_tracks);
    }

    #[test]
    fn conversions_are_asked_for_in_what_the_stream_player_takes_cheapest_first() {
        let plays = |asked: &str| asked.contains("avc1") || asked.contains("mp4a");
        let streams = |asked: &str| !asked.contains("vp8") && !asked.contains("vorbis");
        let said = capabilities(&plays, Some(&streams));
        let converted = said.video.converted.unwrap();
        assert_eq!(converted.containers, [Container::Mp4]);
        assert_eq!(
            converted.video_codecs,
            [
                VideoCodec::H264,
                VideoCodec::Hevc,
                VideoCodec::Av1,
                VideoCodec::Vp9
            ]
        );
        assert_eq!(converted.audio_codecs[0], AudioCodec::Aac);
        assert_eq!(
            said.audio.direct,
            [AudioFormat {
                containers: vec![Container::Mp4],
                codecs: vec![AudioCodec::Aac],
            }]
        );
    }
}
