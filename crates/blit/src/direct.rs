//! Blit's only source: one file or address, played as it is.

use app::{Located, Opened, Pending, Source};
use domain::{ItemId, MediaKind, PlayerCapabilities, QueueItem};
use player::LoadRequest;
use url::Url;

pub struct Direct {
    url: Url,
}

impl Direct {
    /// From the program's arguments, which must be exactly one file or address.
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        if let Some(option) = args.iter().find(|arg| arg.starts_with("--")) {
            return Err(format!("unknown option {option}"));
        }
        match args {
            [] => Err("nothing to play".to_owned()),
            [one] => Ok(Self { url: address(one)? }),
            [_, extra, ..] => Err(format!("unexpected argument {extra:?}")),
        }
    }

    /// A file by its name as the file system has it; an address by its last part.
    fn title(&self) -> String {
        let file = self.url.to_file_path().ok();
        match file.as_deref().and_then(|path| path.file_name()) {
            Some(name) => name.to_string_lossy().into_owned(),
            None => self
                .url
                .path_segments()
                .and_then(|mut parts| parts.next_back())
                .unwrap_or_default()
                .to_owned(),
        }
    }
}

/// An address as it is, anything else as a file.
fn address(arg: &str) -> Result<Url, String> {
    if let Ok(url) = Url::parse(arg)
        && matches!(url.scheme(), "http" | "https" | "file")
    {
        return Ok(url);
    }
    let path = std::fs::canonicalize(arg).map_err(|error| format!("{arg}: {error}"))?;
    Url::from_file_path(&path).map_err(|()| format!("{arg}: not a usable path"))
}

impl Source for Direct {
    fn open(&mut self) -> Pending<Opened> {
        let title = self.title();
        // The id means nothing to anyone: there is one thing to play and `locate` knows which.
        let item = QueueItem::new("the one thing to play", MediaKind::Video, title);
        Box::pin(std::future::ready(Ok(Opened {
            items: vec![item],
            start: 0,
        })))
    }

    fn locate(&mut self, _: &ItemId, _: &PlayerCapabilities) -> Pending<Located> {
        let request = LoadRequest::new(self.url.clone(), MediaKind::Video);
        Box::pin(std::future::ready(Ok(Located {
            request,
            note: None,
            previews: None,
            segments: Vec::new(),
        })))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn from(args: &[&str]) -> Result<Direct, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        Direct::from_args(&args)
    }

    #[test]
    fn an_address_is_taken_as_it_is_and_named_by_its_last_part() {
        let direct = from(&["https://example.test/films/a%20film.mkv?x=1"]).unwrap();
        assert_eq!(
            direct.url.as_str(),
            "https://example.test/films/a%20film.mkv?x=1"
        );
        assert_eq!(direct.title(), "a%20film.mkv");
    }

    #[test]
    fn a_file_is_named_as_the_file_system_names_it() {
        // This source file exists whatever directory the tests run from.
        let direct = from(&[concat!(env!("CARGO_MANIFEST_DIR"), "/src/direct.rs")]).unwrap();
        assert_eq!(direct.url.scheme(), "file");
        assert_eq!(direct.title(), "direct.rs");
        let spaced = Direct {
            url: Url::from_file_path("/films/A Film (2026).mkv").unwrap(),
        };
        assert_eq!(spaced.title(), "A Film (2026).mkv");
    }

    #[test]
    fn anything_but_one_thing_to_play_is_refused() {
        for args in [
            &[][..],
            &["a.mkv", "b.mkv"],
            &["--server", "x"],
            &["/no/such/file.mkv"],
        ] {
            assert!(from(args).is_err(), "{args:?}");
        }
    }
}
