//! Choosing among what a file offers to hear and to read: its audio tracks and its subtitles.

use player::{Track, TrackId, TrackKind};

/// The tracks of one kind, in the file's order.
pub(crate) fn of_kind(tracks: &[Track], kind: TrackKind) -> impl Iterator<Item = &Track> {
    tracks.iter().filter(move |track| track.kind == kind)
}

/// What a language is called, by the three letters or the two a file says it in
/// (ISO 639-2, either of its forms, and 639-1). One this does not know stays as the file
/// has it.
// ponytail: the names in English, of the languages most files are in; the system's own
// names for all of them once the programs are in more than one language themselves.
pub fn language(code: &str) -> &str {
    const NAMES: [(&str, &str); 44] = [
        ("ara ar", "Arabic"),
        ("bul bg", "Bulgarian"),
        ("cat ca", "Catalan"),
        ("ces cze cs", "Czech"),
        ("chi zho zh", "Chinese"),
        ("dan da", "Danish"),
        ("deu ger de", "German"),
        ("ell gre el", "Greek"),
        ("eng en", "English"),
        ("est et", "Estonian"),
        ("fas per fa", "Persian"),
        ("fin fi", "Finnish"),
        ("fra fre fr", "French"),
        ("heb he", "Hebrew"),
        ("hin hi", "Hindi"),
        ("hrv hr", "Croatian"),
        ("hun hu", "Hungarian"),
        ("ind id", "Indonesian"),
        ("isl ice is", "Icelandic"),
        ("ita it", "Italian"),
        ("jpn ja", "Japanese"),
        ("kor ko", "Korean"),
        ("lat la", "Latin"),
        ("lav lv", "Latvian"),
        ("lit lt", "Lithuanian"),
        ("msa may ms", "Malay"),
        ("nld dut nl", "Dutch"),
        ("nor nob no nb", "Norwegian"),
        ("pol pl", "Polish"),
        ("por pt", "Portuguese"),
        ("ron rum ro", "Romanian"),
        ("rus ru", "Russian"),
        ("slk slo sk", "Slovak"),
        ("slv sl", "Slovenian"),
        ("spa es", "Spanish"),
        ("srp sr", "Serbian"),
        ("swe sv", "Swedish"),
        ("tam ta", "Tamil"),
        ("tel te", "Telugu"),
        ("tha th", "Thai"),
        ("tur tr", "Turkish"),
        ("ukr uk", "Ukrainian"),
        ("vie vi", "Vietnamese"),
        ("und", "Unknown language"),
    ];
    let wanted = code.trim().to_ascii_lowercase();
    NAMES
        .iter()
        .find(|(codes, _)| codes.split(' ').any(|one| one == wanted))
        .map_or(code, |(_, name)| name)
}

/// The language's name for a code a file or a server gives, if it says which language.
fn spoken(code: Option<&str>) -> Option<&str> {
    let code = code.map(str::trim).filter(|code| !code.is_empty())?;
    (!code.eq_ignore_ascii_case("und")).then(|| language(code))
}

/// What a kind of sound or of subtitles is called by people, for the name a file has for
/// it. One this does not know is said as the file has it, in capitals.
fn format(codec: &str) -> String {
    known(codec).map_or_else(|| codec.trim().to_ascii_uppercase(), str::to_owned)
}

/// That, of the names this knows.
fn known(codec: &str) -> Option<&'static str> {
    let known = match codec.trim().to_ascii_lowercase().as_str() {
        "subrip" | "srt" => "SRT",
        "ass" => "ASS",
        "ssa" => "SSA",
        "webvtt" | "vtt" => "WebVTT",
        "mov_text" => "Timed text",
        "hdmv_pgs_subtitle" | "pgssub" | "pgs" => "PGS",
        "dvd_subtitle" | "dvdsub" | "vobsub" => "VobSub",
        "dvb_subtitle" | "dvbsub" => "DVB",
        "aac" => "AAC",
        "ac3" => "Dolby Digital",
        "eac3" => "Dolby Digital Plus",
        "truehd" => "Dolby TrueHD",
        "dts" => "DTS",
        "flac" => "FLAC",
        "opus" => "Opus",
        "vorbis" => "Vorbis",
        "mp3" => "MP3",
        "mp2" => "MP2",
        other if other.starts_with("pcm") => "PCM",
        _ => return None,
    };
    Some(known)
}

/// How many channels of sound are called.
fn channels(count: u8) -> Option<String> {
    match count {
        0 => None,
        1 => Some("Mono".to_owned()),
        2 => Some("Stereo".to_owned()),
        6 => Some("5.1".to_owned()),
        8 => Some("7.1".to_owned()),
        count => Some(format!("{count} channels")),
    }
}

/// What a track goes by in a list, and what tells it from another by that name. It goes
/// by its language, as the lists of the programs people know have it; without one by its
/// title, and without that by its place among its kind (`number`, from 1). The rest is
/// what else is known: its title, whether it is forced or for who does not hear, how many
/// channels, what kind it is, and that it is a file of its own.
pub(crate) fn named(track: &Track, number: usize) -> (String, Option<String>) {
    let title = track.title.as_deref().map(str::trim);
    let title = title.filter(|title| !title.is_empty());
    let (name, title) = match (spoken(track.language.as_deref()), title) {
        // A title that only says the language again says nothing.
        (Some(language), title) => (
            language.to_owned(),
            title.filter(|title| !title.eq_ignore_ascii_case(language)),
        ),
        (None, Some(title)) => (title.to_owned(), None),
        (None, None) => (format!("Track {number}"), None),
    };
    let notes = track.notes;
    let mut rest: Vec<String> = title.map(str::to_owned).into_iter().collect();
    rest.extend(notes.forced.then(|| "Forced".to_owned()));
    rest.extend(notes.hearing_impaired.then(|| "SDH".to_owned()));
    rest.extend(notes.channels.and_then(channels));
    let codec = track
        .codec
        .as_deref()
        .filter(|codec| !codec.trim().is_empty());
    rest.extend(codec.map(format));
    rest.extend(notes.external.then(|| "External".to_owned()));
    (name, (!rest.is_empty()).then(|| rest.join(" · ")))
}

/// The same of what a server calls a stream: its words for the language, the format and
/// the rest, with a dash between them. The language goes out in front, by the name the
/// lists here have for it, a format by what people call it, and that a file calls the
/// stream its default is left out: which one plays is what the list shows.
pub fn told(words: &str, code: Option<&str>) -> (String, Option<String>) {
    let Some(language) = spoken(code) else {
        return (words.to_owned(), None);
    };
    let rest = words.split(" - ").map(str::trim);
    let rest: Vec<&str> = rest
        .filter(|part| !part.is_empty())
        .filter(|part| {
            !["default", language]
                .iter()
                .any(|word| part.eq_ignore_ascii_case(word))
        })
        .map(|part| known(part).unwrap_or(part))
        .collect();
    (
        language.to_owned(),
        (!rest.is_empty()).then(|| rest.join(" · ")),
    )
}

/// A track in one line, for saying which is on: its name, and its title where it has one
/// of its own.
pub(crate) fn label(track: &Track, number: usize) -> String {
    let (name, _) = named(track, number);
    let title = track.title.as_deref().map(str::trim);
    match title.filter(|title| !title.is_empty() && !title.eq_ignore_ascii_case(&name)) {
        Some(title) => format!("{name} ({title})"),
        None => name,
    }
}

/// The label of the selected track of a kind, for saying what is on. `None` when none is.
pub(crate) fn selected(tracks: &[Track], kind: TrackKind) -> Option<String> {
    of_kind(tracks, kind)
        .enumerate()
        .find(|(_, track)| track.selected)
        .map(|(index, track)| label(track, index + 1))
}

/// What "the next one" selects: the track after the selected one, around to the first after
/// the last. Among subtitles, having none on comes between the last and the first. `None`
/// when there is nothing to change to.
pub(crate) fn next(tracks: &[Track], kind: TrackKind) -> Option<Option<TrackId>> {
    let tracks: Vec<&Track> = of_kind(tracks, kind).collect();
    let on = tracks.iter().position(|track| track.selected);
    if kind == TrackKind::Subtitle {
        return match on {
            None => tracks.first().map(|track| Some(track.id)),
            Some(on) => Some(tracks.get(on + 1).map(|track| track.id)),
        };
    }
    if tracks.len() < 2 {
        return None;
    }
    let next = on.map_or(0, |on| (on + 1) % tracks.len());
    Some(Some(tracks[next].id))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(id: i64, kind: TrackKind, selected: bool) -> Track {
        Track {
            id: TrackId(id),
            kind,
            title: None,
            language: None,
            codec: None,
            notes: Default::default(),
            selected,
        }
    }

    /// Two audio tracks and two subtitles, with the `on`-th of each selected (from 1; 0 for none).
    fn file(audio_on: i64, subtitle_on: i64) -> Vec<Track> {
        vec![
            track(1, TrackKind::Video, true),
            track(1, TrackKind::Audio, audio_on == 1),
            track(2, TrackKind::Audio, audio_on == 2),
            track(1, TrackKind::Subtitle, subtitle_on == 1),
            track(2, TrackKind::Subtitle, subtitle_on == 2),
        ]
    }

    #[test]
    fn a_track_goes_by_its_title_and_language_or_its_number() {
        let mut one = track(7, TrackKind::Audio, false);
        assert_eq!(label(&one, 2), "Track 2");
        one.language = Some("por".to_owned());
        assert_eq!(label(&one, 2), "Portuguese");
        one.title = Some("Commentary".to_owned());
        assert_eq!(label(&one, 2), "Portuguese (Commentary)");
        // In a list: the language, and beside it what tells it from another in it.
        one.codec = Some("ac3".to_owned());
        one.notes.channels = Some(6);
        let (name, rest) = named(&one, 2);
        assert_eq!(name, "Portuguese");
        assert_eq!(rest.as_deref(), Some("Commentary · 5.1 · Dolby Digital"));
        let mut words = track(3, TrackKind::Subtitle, false);
        words.language = Some("eng".to_owned());
        words.title = Some("English".to_owned());
        words.codec = Some("subrip".to_owned());
        words.notes.hearing_impaired = true;
        words.notes.external = true;
        let (name, rest) = named(&words, 1);
        assert_eq!(name, "English");
        assert_eq!(rest.as_deref(), Some("SDH · SRT · External"));
        // A language nobody said is no name: the title is, or the place.
        words.language = Some("und".to_owned());
        words.title = None;
        assert_eq!(named(&words, 4).0, "Track 4");
        // What a server calls a stream, its language out in front.
        assert_eq!(
            told("Arabic - SUBRIP - External", Some("ara")),
            ("Arabic".to_owned(), Some("SRT · External".to_owned()))
        );
        assert_eq!(
            told("Director - English - AAC - Stereo - Default", Some("eng")),
            (
                "English".to_owned(),
                Some("Director · AAC · Stereo".to_owned())
            )
        );
        assert_eq!(
            told("Whatever it is", None),
            ("Whatever it is".to_owned(), None)
        );
        // Either form of the three letters, the two, and whatever case; one nobody knows
        // stays as it is.
        assert_eq!(language("ger"), "German");
        assert_eq!(language("DEU"), "German");
        assert_eq!(language("pt"), "Portuguese");
        assert_eq!(language("tlh"), "tlh");
        one.language = Some("  ".to_owned());
        assert_eq!(label(&one, 2), "Commentary");
    }

    #[test]
    fn the_selected_track_is_named_by_its_place_among_its_kind() {
        assert_eq!(
            selected(&file(2, 0), TrackKind::Audio).as_deref(),
            Some("Track 2")
        );
        assert_eq!(selected(&file(2, 0), TrackKind::Subtitle), None);
        assert_eq!(
            selected(&file(1, 2), TrackKind::Subtitle).as_deref(),
            Some("Track 2")
        );
    }

    #[test]
    fn the_next_audio_track_goes_around() {
        let next_audio = |on| next(&file(on, 0), TrackKind::Audio);
        assert_eq!(next_audio(1), Some(Some(TrackId(2))));
        assert_eq!(next_audio(2), Some(Some(TrackId(1))));
        // None on, which a player may report for a moment: the first.
        assert_eq!(next_audio(0), Some(Some(TrackId(1))));
        // One track, or none, is nothing to choose from.
        let one = [track(1, TrackKind::Audio, true)];
        assert_eq!(next(&one, TrackKind::Audio), None);
        assert_eq!(next(&[], TrackKind::Audio), None);
    }

    #[test]
    fn the_next_subtitles_go_through_none() {
        let next_subtitles = |on| next(&file(1, on), TrackKind::Subtitle);
        assert_eq!(next_subtitles(0), Some(Some(TrackId(1))));
        assert_eq!(next_subtitles(1), Some(Some(TrackId(2))));
        assert_eq!(next_subtitles(2), Some(None));
        // A single subtitle track is still something to turn on and off.
        let one = |selected| [track(4, TrackKind::Subtitle, selected)];
        assert_eq!(
            next(&one(false), TrackKind::Subtitle),
            Some(Some(TrackId(4)))
        );
        assert_eq!(next(&one(true), TrackKind::Subtitle), Some(None));
        assert_eq!(next(&[], TrackKind::Subtitle), None);
    }
}
