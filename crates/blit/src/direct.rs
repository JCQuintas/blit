//! Blit's only source: one file or address, played as it is. And what Blit starts with.

use app::{Located, Opened, Pending, Source};
use domain::{ItemId, MediaKind, PlayerCapabilities, QueueItem};
use player::LoadRequest;
use std::path::{Path, PathBuf};
use url::Url;

/// What there is to begin with: a folder to list, or something to play.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Folder(PathBuf),
    Play(Url),
}

impl Start {
    /// From the program's arguments: one file, folder or address, or nothing, which is the
    /// folder films are usually in.
    pub fn from_args(args: &[String]) -> Result<Self, String> {
        if let Some(option) = args.iter().find(|arg| arg.starts_with("--")) {
            return Err(format!("unknown option {option}"));
        }
        match args {
            [] => Ok(Self::Folder(Self::usual_folder())),
            [one] => Self::of(one),
            [_, extra, ..] => Err(format!("unexpected argument {extra:?}")),
        }
    }

    /// What `given` is: an address as it is, anything else as a file or a folder, which has
    /// to be there. Looks at the disk for those.
    pub fn of(given: &str) -> Result<Self, String> {
        match Url::parse(given) {
            Ok(url) if matches!(url.scheme(), "http" | "https") => Ok(Self::Play(url)),
            // As the system hands over a file somebody opened with the program.
            Ok(url) if url.scheme() == "file" => match url.to_file_path() {
                Ok(path) => Self::of_path(&path),
                Err(()) => Err(format!("{given}: not a usable path")),
            },
            _ => Self::of_path(Path::new(given)),
        }
    }

    /// The same for what is known to be a path.
    pub fn of_path(path: &Path) -> Result<Self, String> {
        let said = path.display();
        let path = whole(path).map_err(|error| format!("{said}: {error}"))?;
        if path.is_dir() {
            return Ok(Self::Folder(path));
        }
        let url = Url::from_file_path(&path).map_err(|()| format!("{said}: not a usable path"))?;
        Ok(Self::Play(url))
    }

    /// Where films usually are, for a list that was given no folder: the user's folder for
    /// them if there is one, or else the user's own.
    pub fn usual_folder() -> PathBuf {
        let home = std::env::home_dir().unwrap_or_else(|| PathBuf::from("/"));
        let films = home.join(if cfg!(target_os = "macos") {
            "Movies"
        } else {
            "Videos"
        });
        if films.is_dir() { films } else { home }
    }
}

/// The whole way to what is at `path`, which has to be there.
#[cfg(not(windows))]
fn whole(path: &Path) -> std::io::Result<PathBuf> {
    std::fs::canonicalize(path)
}

/// On Windows not as `canonicalize` has it: that begins with `\\?\`, which the list of
/// files would show as it is, and which not everything that is handed a path takes.
#[cfg(windows)]
fn whole(path: &Path) -> std::io::Result<PathBuf> {
    path.metadata()?;
    std::path::absolute(path)
}

pub struct Direct {
    url: Url,
}

impl Direct {
    pub fn new(url: Url) -> Self {
        Self { url }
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

    fn from(args: &[&str]) -> Result<Start, String> {
        let args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        Start::from_args(&args)
    }

    /// What is to be played, as a source.
    fn played(args: &[&str]) -> Direct {
        match from(args) {
            Ok(Start::Play(url)) => Direct::new(url),
            other => panic!("{args:?} gave {other:?}"),
        }
    }

    // This crate's sources exist whatever directory the tests run from.
    const HERE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src");

    #[test]
    fn an_address_is_taken_as_it_is_and_named_by_its_last_part() {
        let direct = played(&["https://example.test/films/a%20film.mkv?x=1"]);
        assert_eq!(
            direct.url.as_str(),
            "https://example.test/films/a%20film.mkv?x=1"
        );
        assert_eq!(direct.title(), "a%20film.mkv");
    }

    #[test]
    fn a_file_is_named_as_the_file_system_names_it() {
        let direct = played(&[&format!("{HERE}/direct.rs")]);
        assert_eq!(direct.url.scheme(), "file");
        assert_eq!(direct.title(), "direct.rs");
        // Whether it is there does not matter for a name; where a path begins does, by system.
        let spaced = Path::new(HERE).join("A Film (2026).mkv");
        let spaced = Direct::new(Url::from_file_path(spaced).unwrap());
        assert_eq!(spaced.title(), "A Film (2026).mkv");
    }

    #[test]
    fn a_file_the_system_hands_over_is_played_and_a_folder_listed() {
        // The system names a file by an address of its own kind.
        let handed = Url::from_file_path(format!("{HERE}/direct.rs")).unwrap();
        let direct = played(&[handed.as_str()]);
        assert_eq!(direct.title(), "direct.rs");
        let here = whole(Path::new(HERE)).unwrap();
        assert_eq!(from(&[HERE]), Ok(Start::Folder(here.clone())));
        let handed = Url::from_file_path(HERE).unwrap();
        assert_eq!(from(&[handed.as_str()]), Ok(Start::Folder(here)));
        // With nothing asked for there is a folder to list all the same.
        assert!(matches!(from(&[]), Ok(Start::Folder(_))));
    }

    #[test]
    fn more_than_one_thing_and_what_is_not_there_are_refused() {
        for args in [
            &["a.mkv", "b.mkv"][..],
            &["--server", "x"],
            &["/no/such/file.mkv"],
            &["file:///no/such/file.mkv"],
        ] {
            assert!(from(args).is_err(), "{args:?}");
        }
    }
}
