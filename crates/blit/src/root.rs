//! Blit's window: the list of files to pick from, or the player with what was picked or
//! handed over.

use crate::{
    direct::{Direct, Start},
    files::{self, Files, Picked},
};
use app::{Back, Check, Finished, PlayerOptions, PlayerView};
use futures::StreamExt as _;
use gpui::{Context, Entity, ExternalPaths, Subscription, Task, Window, div, prelude::*};
use platform::storage::FileValues;
use std::path::PathBuf;
use url::Url;

/// Where Blit keeps the little that it keeps, which is how loud it plays:
/// `BLIT_CONFIG_DIR`, or the place the system has for such things.
fn settings_dir() -> Option<PathBuf> {
    let env = |name: &str| {
        std::env::var_os(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    env("BLIT_CONFIG_DIR")
        .or_else(|| platform::storage::settings_dir(crate::IDENTIFIER, "Blit", env))
}

enum Screen {
    Files {
        files: Entity<Files>,
        _picked: Subscription,
    },
    Playing {
        player: Entity<PlayerView>,
        /// Hears the player being left. `None` where there is nowhere to go back to.
        _left: Option<[Subscription; 2]>,
    },
}

pub(crate) struct Root {
    screen: Screen,
    scripted: bool,
    /// The folder the list goes back to after what plays: where that is, if it is a file.
    folder: PathBuf,
    /// The file that plays, for the list to be on afterwards.
    played: Option<PathBuf>,
    _given: Task<()>,
}

impl Root {
    pub(crate) fn new(
        start: Start,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        files::bind_keys(cx);
        let scripted = check.is_some();
        // A scripted run plays as it always does, and leaves what is kept alone.
        if !scripted {
            match settings_dir() {
                Some(dir) => app::sound::keep(FileValues::new(dir), cx),
                None => log::warn!(
                    "how loud it is will not be kept: the environment names no home directory"
                ),
            }
        }
        if let Some(check) = check {
            let this = cx.weak_entity();
            check.start(window, cx, move |_, cx| {
                this.update(cx, |this, cx| this.check(cx)).unwrap_or(false)
            });
        }
        // What the system hands the program to open, as it starts or while it runs: a file
        // somebody opened with it in the Finder.
        let given = app::opened(cx);
        let _given = cx.spawn_in(window, async move |this, cx| {
            let Some(mut given) = given else {
                return;
            };
            while let Some(address) = given.next().await {
                let taken = this.update_in(cx, |this, window, cx| {
                    this.given(move || Start::of(&address), window, cx);
                });
                if taken.is_err() {
                    break;
                }
            }
        });
        let (screen, folder, played) = match start {
            Start::Folder(folder) => (Self::list(folder.clone(), None, window, cx), folder, None),
            // Asked for on the command line: played, and that is all, as ever.
            Start::Play(url) => {
                let (folder, played) = beside(&url);
                let screen = Self::player(url, false, scripted, window, cx);
                (screen, folder.unwrap_or_else(Start::usual_folder), played)
            }
        };
        Self {
            screen,
            scripted,
            folder,
            played,
            _given,
        }
    }

    /// The list of `folder`, on `on` if it is in there, with the keys.
    fn list(
        folder: PathBuf,
        on: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let files = cx.new(|cx| Files::new(folder, on, cx));
        let _picked = cx.subscribe_in(&files, window, |this, _, Picked(path), window, cx| {
            let path = path.clone();
            this.given(move || Start::of_path(&path), window, cx);
        });
        let keyboard = files.read(cx).focus_handle();
        window.focus(&keyboard, cx);
        Screen::Files { files, _picked }
    }

    /// The player with `url`. With `back` it can be left for the list.
    fn player(
        url: Url,
        back: bool,
        scripted: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Screen {
        let options = PlayerOptions {
            scripted,
            can_go_back: back,
        };
        let source = Box::new(Direct::new(url));
        let player = cx.new(|cx| PlayerView::new(source, options, window, cx));
        let _left = back.then(|| {
            [
                cx.subscribe_in(&player, window, |this, _, _: &Back, window, cx| {
                    this.leave(window, cx);
                }),
                // When it has played to its end there is nothing to look at here.
                cx.subscribe_in(&player, window, |this, _, _: &Finished, window, cx| {
                    this.leave(window, cx);
                }),
            ]
        });
        Screen::Playing { player, _left }
    }

    /// Back from the player to the list, on what played.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Dropping the player ends playback.
        self.screen = Self::list(self.folder.clone(), self.played.take(), window, cx);
        cx.notify();
    }

    /// Something to open came from the list or from outside. `find` says what it is, and
    /// looks at the disk for that, so it is asked out of the way. A folder is listed,
    /// anything else played.
    fn given(
        &mut self,
        find: impl FnOnce() -> Result<Start, String> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = cx.background_executor().spawn(async move { find() });
        cx.spawn_in(window, async move |this, cx| {
            let found = found.await;
            this.update_in(cx, |this, window, cx| match found {
                Ok(Start::Folder(folder)) => {
                    this.folder = folder.clone();
                    this.screen = Self::list(folder, None, window, cx);
                    cx.notify();
                }
                Ok(Start::Play(url)) => {
                    let (folder, played) = beside(&url);
                    this.folder = folder.unwrap_or_else(|| this.folder.clone());
                    this.played = played;
                    // A player that was there goes as this one takes its place.
                    this.screen = Self::player(url, true, this.scripted, window, cx);
                    cx.notify();
                }
                // Said without the address: one that is no file may carry a secret.
                Err(_) => log::warn!("what was handed over to open could not be opened"),
            })
            .ok();
        })
        .detach();
    }

    /// A scripted run's verdict: prints what the window shows. True if what plays moved, or
    /// if the list has something in it.
    fn check(&mut self, cx: &mut Context<Self>) -> bool {
        match &self.screen {
            Screen::Files { files, .. } => {
                let files = files.read(cx);
                println!("check: screen=files {}", files.summary());
                files.has_entries()
            }
            Screen::Playing { player, .. } => player.update(cx, |player, cx| player.check(cx)),
        }
    }
}

/// The folder a file is in and the file itself, for an address that is a file's.
fn beside(url: &Url) -> (Option<PathBuf>, Option<PathBuf>) {
    let file = (url.scheme() == "file")
        .then(|| url.to_file_path().ok())
        .flatten();
    let folder = file.as_deref().and_then(|file| file.parent());
    (folder.map(PathBuf::from), file)
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Each screen paints its own background: under the player there must be none where
        // the picture shows through the window.
        let screen = match &self.screen {
            Screen::Files { files, .. } => files.clone().into_any_element(),
            Screen::Playing { player, .. } => player.clone().into_any_element(),
        };
        // A file dropped anywhere on the window is played, a folder listed.
        div().size_full().child(screen).on_drop(cx.listener(
            |this, dropped: &ExternalPaths, window, cx| {
                if let Some(path) = dropped.paths().first().cloned() {
                    this.given(move || Start::of_path(&path), window, cx);
                }
            },
        ))
    }
}
