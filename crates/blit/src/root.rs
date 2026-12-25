//! Blit's window: with nothing to play, its mark, what to do, and a button for the
//! system's own dialog, all of it a place to drop a file on (docs/decisions/0067); for a
//! controller, which cannot work that dialog, and for a folder, the list of files; or the
//! player with what was picked or handed over.

use crate::{
    direct::{Direct, Start},
    files::{self, Files, Picked},
};
use app::{Back, Check, Icon, PlayerOptions, PlayerView, pad, size::sized, theme};
use futures::StreamExt as _;
use gpui::{
    App, Context, Div, Entity, ExternalPaths, FocusHandle, KeyBinding, Menu, MenuItem,
    PathPromptOptions, Subscription, Task, Window, actions, div, prelude::*, rgb,
};
use platform::storage::FileValues;
use std::path::PathBuf;
use url::Url;

actions!(
    blit,
    [
        /// Asks for a file to play with the system's own dialog.
        OpenFile,
        /// Shows the program's own list of files, which a controller can work.
        Browse
    ]
);

/// The key context of the screen that has nothing to play.
const CONTEXT: &str = "Welcome";

/// How high a window has to be, in points, for that screen to have room for the mark
/// above its words.
const ROOM_FOR_MARK: f32 = 330.;

/// Blit's mark, as its icon has it: a triangle of blocks that points on, five in its
/// first column and one in its last.
fn mark() -> Div {
    let columns = theme::MARK.iter().enumerate().map(|(column, colour)| {
        let blocks = (column..theme::MARK.len())
            .map(|_| div().size(sized(18.)).rounded(sized(3.)).bg(rgb(*colour)));
        div().flex().flex_col().gap(sized(3.)).children(blocks)
    });
    div()
        .debug_selector(|| "mark".to_owned())
        .flex()
        .items_center()
        .gap(sized(3.))
        .children(columns)
}

/// The key that asks for a file, anywhere in the program: the one every program has for it.
const OPEN_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-o"
} else {
    "ctrl-o"
};

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(OPEN_KEY, OpenFile, None),
        KeyBinding::new("enter", OpenFile, Some(CONTEXT)),
        KeyBinding::new("space", OpenFile, Some(CONTEXT)),
        // A controller's buttons (`app::pad`).
        KeyBinding::new("padaccept", Browse, Some(CONTEXT)),
        KeyBinding::new("padstart", Browse, Some(CONTEXT)),
    ]);
    // Where a program's commands are looked for on a Mac: the menu bar.
    app::menu_bar(
        "Blit",
        vec![Menu::new("File").items([MenuItem::action("Open…", OpenFile)])],
        cx,
    );
}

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
    /// Nothing to play, and nothing asked for.
    Welcome,
    Files {
        files: Entity<Files>,
        _picked: Subscription,
    },
    Playing {
        player: Entity<PlayerView>,
        /// Hears the player being left. `None` where there is nowhere to go back to.
        _left: Option<Subscription>,
    },
}

pub(crate) struct Root {
    screen: Screen,
    scripted: bool,
    /// The folder the list goes back to after what plays: where that is, if it is a file.
    folder: PathBuf,
    /// The file that plays, for the list to be on afterwards.
    played: Option<PathBuf>,
    /// Leaving the player goes to the list: what plays was picked there.
    listed: bool,
    /// The system's dialog is open. In a scripted run, which opens none: it was asked for.
    asking: bool,
    /// Where the keys are while there is nothing to play.
    focus: FocusHandle,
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
        bind_keys(cx);
        let scripted = check.is_some();
        let focus = cx.focus_handle();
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
            Start::Nothing => {
                window.focus(&focus, cx);
                (Screen::Welcome, Start::usual_folder(), None)
            }
            Start::Folder(folder) => (Self::list(folder.clone(), None, window, cx), folder, None),
            // Asked for on the command line: played, and that is all, as ever.
            Start::Play(url) => {
                let (folder, played) = beside(&url);
                let screen = Self::player(url, false, scripted, window, cx);
                (screen, folder.unwrap_or_else(Start::usual_folder), played)
            }
        };
        Self {
            listed: matches!(screen, Screen::Files { .. }),
            screen,
            scripted,
            folder,
            played,
            asking: false,
            focus,
            _given,
        }
    }

    /// Asks for a file with the system's own dialog, and plays what is picked there. Where
    /// the system has none to show, the list is what there is.
    fn ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // A scripted run asks nobody: `BLIT_PICK` says what would have been picked.
        if self.scripted {
            self.asking = true;
            if let Some(path) = std::env::var_os("BLIT_PICK").map(PathBuf::from) {
                self.given(move || Start::of_path(&path), window, cx);
            }
            return;
        }
        // One dialog at a time.
        if std::mem::replace(&mut self.asking, true) {
            return;
        }
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let answered = asked.await;
            this.update_in(cx, |this, window, cx| {
                this.asking = false;
                match answered {
                    Ok(Ok(Some(picked))) => {
                        if let Some(path) = picked.into_iter().next() {
                            this.given(move || Start::of_path(&path), window, cx);
                        }
                    }
                    // Thought better of.
                    Ok(Ok(None)) => {}
                    Ok(Err(_)) | Err(_) => {
                        log::warn!("the system showed no dialog to pick a file with");
                        this.browse(window, cx);
                    }
                }
            })
            .ok();
        })
        .detach();
    }

    /// Shows the list of files, where films usually are. Not over what plays.
    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.screen, Screen::Welcome) {
            self.folder = Start::usual_folder();
            self.screen = Self::list(self.folder.clone(), None, window, cx);
            cx.notify();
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
        // Played to its end, it stays, on its last picture, to be played again or left
        // (docs/decisions/0067): nothing here goes anywhere unasked.
        let _left = back.then(|| {
            cx.subscribe_in(&player, window, |this, _, _: &Back, window, cx| {
                this.leave(window, cx);
            })
        });
        Screen::Playing { player, _left }
    }

    /// Back from the player to where what played was picked: the list, on it, or the
    /// screen with nothing to play.
    fn leave(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Dropping the player ends playback.
        self.screen = if self.listed {
            Self::list(self.folder.clone(), self.played.take(), window, cx)
        } else {
            window.focus(&self.focus, cx);
            Screen::Welcome
        };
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
                // Nothing is never found.
                Ok(Start::Nothing) => {}
                Ok(Start::Folder(folder)) => {
                    this.folder = folder.clone();
                    this.screen = Self::list(folder, None, window, cx);
                    cx.notify();
                }
                Ok(Start::Play(url)) => {
                    // Back from it goes to the list if that is where it was picked, or
                    // where what it takes the place of was.
                    this.listed = match this.screen {
                        Screen::Welcome => false,
                        Screen::Files { .. } => true,
                        Screen::Playing { .. } => this.listed,
                    };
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
            // Nothing moves here and nothing is listed: it is there, which is all.
            Screen::Welcome => {
                println!("check: screen=welcome asked={}", self.asking);
                true
            }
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

impl Root {
    /// What there is with nothing to play: where to drop a file, and the button that asks
    /// for one. One thing said and one thing to press, as such a screen has them wherever
    /// people know it from.
    fn welcome(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        // A file held over the window: the screen says what letting go of it does.
        let held = cx.has_active_drag();
        // The button does what whoever presses it can go on with: the system's dialog for
        // a pointer or the keys, the program's own list for a controller, which is said
        // while one is in use, its button on it.
        let cap = app::legend::press_on_fill(pad::Button::Accept, cx);
        let by_pad = cap.is_some();
        let (title, how, press) = match (held, by_pad) {
            (true, _) => ("Drop to play", "A folder opens as a list.", "Open…"),
            (false, true) => ("Play a video", "Pick one from your folders.", "Browse…"),
            (false, false) => (
                "Play a video",
                "Drop a file or a folder here, or open one.",
                "Open…",
            ),
        };
        let open = div()
            .id("open")
            .debug_selector(|| "open".to_owned())
            .h(sized(36.))
            .px_4()
            .flex()
            .items_center()
            .gap_2()
            .rounded_md()
            .bg(rgb(theme::ACCENT_FILL))
            .text_color(rgb(theme::WHITE))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(theme::ACCENT_FILL_OVER)))
            .active(|style| style.bg(rgb(theme::ACCENT_DIM)))
            .child(cap.map_or_else(
                || {
                    Icon::Folder
                        .element()
                        .size(sized(16.))
                        .text_color(rgb(theme::WHITE))
                        .into_any_element()
                },
                IntoElement::into_any_element,
            ))
            .child(press)
            .on_click(cx.listener(move |this, _, window, cx| {
                if by_pad {
                    this.browse(window, cx);
                } else {
                    this.ask(window, cx);
                }
            }));
        // The mark goes first where the window is too low for all of it.
        let room = f32::from(window.viewport_size().height) / app::size::times(window);
        let words = div()
            .flex()
            .flex_col()
            .items_center()
            .gap(sized(6.))
            .child(
                div()
                    .text_2xl()
                    .text_color(rgb(if held { theme::ACCENT } else { theme::TEXT }))
                    .child(title),
            )
            .child(
                div()
                    .max_w(sized(340.))
                    .text_center()
                    .text_color(rgb(theme::TEXT_QUIET))
                    .child(how),
            );
        div()
            .size_full()
            .p(sized(12.))
            .bg(rgb(theme::GROUND))
            // Without a style of its own for a file held over it, nothing here would be
            // drawn anew when one comes.
            .drag_over::<ExternalPaths>(|style, _, _, _| style.bg(rgb(theme::GROUND)))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    // The line around all of it shows while a file is held over the
                    // window: where it can be let go is everywhere.
                    .rounded(sized(14.))
                    .border_2()
                    .border_dashed()
                    .border_color(rgb(if held { theme::ACCENT } else { theme::GROUND }))
                    .when(held, |frame| frame.bg(rgb(theme::SURFACE)))
                    .children((room >= ROOM_FOR_MARK).then(|| mark().mb(sized(28.))))
                    .child(words)
                    .child(open.mt(sized(22.))),
            )
            .into_any_element()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Each screen paints its own background: under the player there must be none where
        // the picture shows through the window.
        let screen = match &self.screen {
            Screen::Welcome => self.welcome(window, cx),
            Screen::Files { files, .. } => files.clone().into_any_element(),
            Screen::Playing { player, .. } => player.clone().into_any_element(),
        };
        // A file dropped anywhere on the window is played, a folder listed.
        div()
            .size_full()
            .child(screen)
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| this.ask(window, cx)))
            .on_action(cx.listener(|this, _: &Browse, window, cx| this.browse(window, cx)))
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                if let Some(path) = dropped.paths().first().cloned() {
                    this.given(move || Start::of_path(&path), window, cx);
                }
            }))
    }
}
