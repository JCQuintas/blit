//! What somebody last picked for a series: the language its audio is to be in, and that of
//! its subtitles, or that there are to be none. Kept as lines of text, one for each user and
//! series: the user's id, the series', the audio and the subtitles.

/// How many series are kept. The ones longest ago go first.
const MOST: usize = 200;
/// Stands for nothing picked, and for no subtitles.
const UNSAID: &str = "*";
const NONE: &str = "-";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Choice {
    /// The language of the audio, if one was picked.
    pub(crate) audio: Option<String>,
    /// The language of the subtitles; `Some(None)` is that there are to be none.
    pub(crate) subtitles: Option<Option<String>>,
}

/// A language as it is kept and compared: what a file says of a track, in lower case, if
/// that is a word that can stand in a line (letters, digits and hyphens, sixteen at most).
pub(crate) fn word(language: &str) -> Option<String> {
    let language = language.trim().to_ascii_lowercase();
    let fits = |sign: char| sign.is_ascii_alphanumeric() || sign == '-';
    let plain = !language.is_empty() && language.len() <= 16 && language.chars().all(fits);
    // Not what stands for something else.
    (plain && language != NONE).then_some(language)
}

/// Whether a line is this user's for this series.
fn of(line: &str, user: &str, series: &str) -> bool {
    let mut words = line.split(' ');
    words.next() == Some(user) && words.next() == Some(series)
}

/// What `kept` says this user picked for this series. Nothing, if it says nothing.
pub(crate) fn read(kept: &str, user: &str, series: &str) -> Choice {
    let Some(line) = kept.lines().rev().find(|line| of(line, user, series)) else {
        return Choice::default();
    };
    let mut words = line.split(' ').skip(2);
    let audio = words.next().and_then(word);
    let subtitles = match words.next() {
        Some(NONE) => Some(None),
        Some(language) => word(language).map(Some),
        None => None,
    };
    Choice { audio, subtitles }
}

/// `kept` with `choice` as this user's for this series, as its last line, and with no more
/// lines than are kept.
pub(crate) fn write(kept: &str, user: &str, series: &str, choice: &Choice) -> String {
    // Ids are one word each. One that is not would be read as somebody else's line.
    if [user, series]
        .iter()
        .any(|id| id.is_empty() || id.contains(char::is_whitespace))
    {
        return kept.to_owned();
    }
    let subtitles = match &choice.subtitles {
        None => UNSAID,
        Some(None) => NONE,
        Some(Some(language)) => language.as_str(),
    };
    let audio = choice.audio.as_deref().unwrap_or(UNSAID);
    let line = format!("{user} {series} {audio} {subtitles}");
    let mut lines: Vec<&str> = kept
        .lines()
        .filter(|line| !of(line, user, series))
        .collect();
    lines.push(&line);
    lines[lines.len().saturating_sub(MOST)..].join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice(audio: Option<&str>, subtitles: Option<Option<&str>>) -> Choice {
        Choice {
            audio: audio.map(str::to_owned),
            subtitles: subtitles.map(|language| language.map(str::to_owned)),
        }
    }

    #[test]
    fn what_was_picked_is_read_back_for_that_user_and_series_alone() {
        let kept = write("", "ana", "show", &choice(Some("por"), None));
        let kept = write(&kept, "bo", "show", &choice(None, Some(None)));
        let kept = write(
            &kept,
            "ana",
            "other",
            &choice(Some("eng"), Some(Some("por"))),
        );
        assert_eq!(read(&kept, "ana", "show"), choice(Some("por"), None));
        assert_eq!(read(&kept, "bo", "show"), choice(None, Some(None)));
        assert_eq!(
            read(&kept, "ana", "other"),
            choice(Some("eng"), Some(Some("por")))
        );
        assert_eq!(read(&kept, "bo", "other"), Choice::default());
        assert_eq!(read("", "ana", "show"), Choice::default());

        // Picked again: one line for it, the last, and the others as they were.
        let kept = write(
            &kept,
            "ana",
            "show",
            &choice(Some("por"), Some(Some("eng"))),
        );
        assert_eq!(kept.lines().count(), 3);
        assert_eq!(kept.lines().last(), Some("ana show por eng"));
        assert_eq!(read(&kept, "bo", "show"), choice(None, Some(None)));
    }

    #[test]
    fn only_so_many_series_are_kept_and_the_latest_stay() {
        let mut kept = String::new();
        for series in 0..MOST + 5 {
            let series = format!("s{series}");
            kept = write(&kept, "ana", &series, &choice(Some("por"), None));
        }
        assert_eq!(kept.lines().count(), MOST);
        assert_eq!(read(&kept, "ana", "s4"), Choice::default());
        assert_eq!(read(&kept, "ana", "s5"), choice(Some("por"), None));
    }

    #[test]
    fn what_cannot_stand_in_a_line_is_not_kept_or_believed() {
        assert_eq!(word(" POR "), Some("por".to_owned()));
        assert_eq!(word("pt-BR"), Some("pt-br".to_owned()));
        for not_one in ["", "two words", "a\nb", "-", "*", "seventeen-letters"] {
            assert_eq!(word(not_one), None, "{not_one:?}");
        }
        // An id of two words would be somebody else's line.
        assert_eq!(write("", "an a", "show", &choice(Some("por"), None)), "");
        // A line somebody wrote by hand, with more or less on it than there should be.
        assert_eq!(read("ana show", "ana", "show"), Choice::default());
        assert_eq!(
            read("ana show por", "ana", "show"),
            choice(Some("por"), None)
        );
        assert_eq!(
            read("ana show * - more", "ana", "show"),
            choice(None, Some(None))
        );
        assert_eq!(read("ana show ?? !!", "ana", "show"), Choice::default());
    }
}
