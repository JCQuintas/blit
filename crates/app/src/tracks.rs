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
pub(crate) fn language(code: &str) -> &str {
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

/// What a track goes by in a list: its title and its language, whichever it has, or else its
/// place among its kind (`number`, from 1).
pub(crate) fn label(track: &Track, number: usize) -> String {
    let said = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
    let named = said(&track.language).map(|code| language(&code).to_owned());
    match (said(&track.title), named) {
        (Some(title), Some(language)) => format!("{title} ({language})"),
        (Some(only), None) | (None, Some(only)) => only,
        (None, None) => format!("Track {number}"),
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
        assert_eq!(label(&one, 2), "Commentary (Portuguese)");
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
