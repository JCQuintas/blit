//! Blit's window: with nothing to play, its mark, what to do, and a button for the
//! system's own dialog, all of it a place to drop a file on (docs/decisions/0067); for a
//! controller, which cannot work that dialog, and for a folder, the list of files; or the
//! player with what was picked or handed over. Over the first two, what there is to set
//! (docs/decisions/0077).

use crate::{
    direct::{Direct, Start},
    files::{self, Files, Picked},
};
use app::{
    Back, Check, Icon, PlayerOptions, PlayerView, legend, pad,
    parts::{self, Fill, Mark},
    settings::{self, Left, Section, Settings},
    size::{self, sized},
    theme,
};
use futures::StreamExt as _;
use gpui::{
    App, Context, Entity, ExternalPaths, FocusHandle, KeyBinding, Menu, MenuItem,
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
        Browse,
        /// Shows what there is to set.
        OpenSettings
    ]
);

/// The key context of the screen that has nothing to play.
const CONTEXT: &str = "Welcome";

/// How high the mark is on that screen, in points, and how high a window has to be for
/// the screen to have room for it above its words.
const MARK: f32 = 104.;
const ROOM_FOR_MARK: f32 = 380.;

/// The key that asks for a file, anywhere in the program: the one every program has for it.
const OPEN_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-o"
} else {
    "ctrl-o"
};

/// The key for what there is to set: the one a Mac's programs have for their settings,
/// and its like elsewhere.
const SETTINGS_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-,"
} else {
    "ctrl-,"
};

fn bind_keys(cx: &mut App) {
    settings::bind_keys(cx);
    cx.bind_keys([
        KeyBinding::new(OPEN_KEY, OpenFile, None),
        KeyBinding::new(SETTINGS_KEY, OpenSettings, None),
        KeyBinding::new("enter", OpenFile, Some(CONTEXT)),
        KeyBinding::new("space", OpenFile, Some(CONTEXT)),
        // A controller's buttons (`app::pad`): the one in its middle is for what there is
        // to set, here and at the list of files.
        KeyBinding::new("padaccept", Browse, Some(CONTEXT)),
        KeyBinding::new("padstart", OpenSettings, Some(CONTEXT)),
        KeyBinding::new("padstart", OpenSettings, Some(files::CONTEXT)),
    ]);
    // Where a program's commands are looked for on a Mac: the menu bar, and its settings
    // under its name there.
    app::menu_bar(
        "Blit",
        vec![MenuItem::action("Settings…", OpenSettings)],
        vec![Menu::new("File").items([MenuItem::action("Open…", OpenFile)])],
        cx,
    );
}

/// The sign for what there is to set, to click, and before it a controller's button for
/// it while one is in use.
pub(crate) fn settings_sign(cx: &App) -> gpui::Div {
    let sign = parts::sign("settings", Icon::Options, 40.)
        .debug_selector(|| "settings".to_owned())
        .on_click(|_, window, cx| window.dispatch_action(Box::new(OpenSettings), cx));
    div()
        .flex()
        .items_center()
        .gap(sized(6.))
        .children(legend::press(pad::Button::Start, cx))
        .child(sign)
}

/// Where Blit keeps the little that it keeps, which is how loud it plays, how subtitles
/// look and how big everything is: `BLIT_CONFIG_DIR`, or the place the system has for
/// such things.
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
    /// What there is to set, over the screen it was asked for at, which is gone back to.
    Settings {
        view: Entity<Settings>,
        _left: Subscription,
        under: Box<Screen>,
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
        // A scripted run plays as it always does, and leaves what is kept alone; so does
        // a test.
        if !scripted && !cfg!(test) {
            match settings_dir() {
                Some(dir) => {
                    size::keep(FileValues::new(dir.clone()), cx);
                    app::sound::keep(FileValues::new(dir.clone()), cx);
                    app::subtitles::keep(FileValues::new(dir), cx);
                }
                None => log::warn!(
                    "what is set will not be kept: the environment names no home directory"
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
            ..PlayerOptions::default()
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

    /// Shows what there is to set: how subtitles look, and how big everything is. Not
    /// over what plays, whose own lists have what is about it.
    fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Welcome | Screen::Files { .. }) {
            return;
        }
        let version = env!("CARGO_PKG_VERSION");
        let general = Section::new("General", Icon::Options, vec![settings::size_row()])
            .under(format!("Blit {version}"));
        let sections = vec![settings::subtitle_section(), general];
        let view = cx.new(|cx| Settings::new(sections, cx));
        let _left = cx.subscribe_in(&view, window, |this, _, _: &Left, window, cx| {
            this.leave_settings(window, cx);
        });
        window.focus(&view.read(cx).focus_handle(), cx);
        let under = Box::new(std::mem::replace(&mut self.screen, Screen::Welcome));
        self.screen = Screen::Settings { view, _left, under };
        cx.notify();
    }

    /// Back from what there is to set to the screen it was asked for at, with the keys.
    fn leave_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.screen = match std::mem::replace(&mut self.screen, Screen::Welcome) {
            Screen::Settings { under, .. } => *under,
            other => other,
        };
        match &self.screen {
            Screen::Files { files, .. } => window.focus(&files.read(cx).focus_handle(), cx),
            Screen::Welcome => window.focus(&self.focus, cx),
            Screen::Playing { .. } | Screen::Settings { .. } => {}
        }
        cx.notify();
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
                    this.listed = match &this.screen {
                        Screen::Welcome => false,
                        Screen::Files { .. } => true,
                        Screen::Playing { .. } => this.listed,
                        // As from the screen it is over.
                        Screen::Settings { under, .. } => matches!(**under, Screen::Files { .. }),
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
            // Nothing moves here either.
            Screen::Settings { view, .. } => {
                println!("check: screen=settings {}", view.read(cx).said(cx));
                true
            }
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
        let open = parts::button("open", Fill::White)
            .debug_selector(|| "open".to_owned())
            .child(cap.map_or_else(
                || Icon::Folder.sized(20., theme::INK).into_any_element(),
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
            .gap(sized(10.))
            .child(parts::title(title, 46.).when(held, |title| title.text_color(rgb(theme::VOLT))))
            .child(
                div()
                    .max_w(sized(360.))
                    .text_center()
                    .text_color(rgb(theme::TEXT_SOFT))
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
            .relative()
            // What there is to set, in the corner: out of the way of the one thing to do.
            .child(
                div()
                    .absolute()
                    .top(sized(20.))
                    .right(sized(24.))
                    .child(settings_sign(cx)),
            )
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
                    .border_color(rgb(if held { theme::VOLT } else { theme::GROUND }))
                    .when(held, |frame| frame.bg(rgb(theme::SHELF)))
                    .children(
                        (room >= ROOM_FOR_MARK)
                            .then(|| parts::mark(Mark::Blit, MARK).mb(sized(32.))),
                    )
                    .child(words)
                    // The one thing to press here, and so where the selection is, unless
                    // a file is on its way.
                    .child(parts::ringed(open, !held, 8.).mt(sized(28.))),
            )
            .into_any_element()
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Everything under here at the size picked, as far as the window has room.
        size::fit(window, false, cx);
        // Each screen paints its own background: under the player there must be none where
        // the picture shows through the window.
        let screen = match &self.screen {
            Screen::Welcome => self.welcome(window, cx),
            Screen::Files { files, .. } => files.clone().into_any_element(),
            Screen::Playing { player, .. } => player.clone().into_any_element(),
            Screen::Settings { view, .. } => view.clone().into_any_element(),
        };
        // What there is to set is asked for where it shows: elsewhere nothing hears of
        // it, and the menu bar's entry for it is grey.
        let settable = matches!(self.screen, Screen::Welcome | Screen::Files { .. });
        // A file dropped anywhere on the window is played, a folder listed.
        div()
            .size_full()
            .font_family(theme::FONT)
            .child(screen)
            .on_action(cx.listener(|this, _: &OpenFile, window, cx| this.ask(window, cx)))
            .on_action(cx.listener(|this, _: &Browse, window, cx| this.browse(window, cx)))
            .when(settable, |root| {
                root.on_action(
                    cx.listener(|this, _: &OpenSettings, window, cx| this.settings(window, cx)),
                )
            })
            .on_drop(cx.listener(|this, dropped: &ExternalPaths, window, cx| {
                if let Some(path) = dropped.paths().first().cloned() {
                    this.given(move || Start::of_path(&path), window, cx);
                }
            }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{TestAppContext, VisualTestContext};

    fn screen(root: &Entity<Root>, cx: &mut VisualTestContext) -> String {
        root.read_with(cx, |root, cx| match &root.screen {
            Screen::Welcome => "welcome".to_owned(),
            Screen::Files { .. } => "files".to_owned(),
            Screen::Playing { .. } => "playing".to_owned(),
            Screen::Settings { view, .. } => view.read(cx).said(cx),
        })
    }

    #[gpui::test]
    fn what_there_is_to_set_is_over_the_screen_it_was_asked_for_at(cx: &mut TestAppContext) {
        let (root, cx) =
            cx.add_window_view(|window, cx| Root::new(Start::Nothing, None, window, cx));
        cx.run_until_parked();
        assert_eq!(screen(&root, cx), "welcome");
        // The sign in the corner is there to click.
        let sign = cx.debug_bounds("settings").map(|bounds| bounds.center());
        cx.simulate_click(sign.unwrap(), gpui::Modifiers::none());
        assert_eq!(
            screen(&root, cx),
            "section=\"Subtitles\" setting=\"Size\" set=\"0\""
        );
        // The keys are the screen's: both programs have the one.
        cx.simulate_keystrokes("tab right");
        assert_eq!(
            screen(&root, cx),
            "section=\"General\" setting=\"Size of everything\" set=\"1\""
        );
        assert_eq!(cx.update(|_, cx| size::picked(cx).screen()), 1);
        cx.simulate_keystrokes("left escape");
        assert_eq!(screen(&root, cx), "welcome");
        // The key every program has for its settings, and a controller's middle button.
        cx.simulate_keystrokes(SETTINGS_KEY);
        assert!(screen(&root, cx).starts_with("section="));
        cx.simulate_keystrokes("escape");
        let start = pad::Press {
            button: pad::Button::Start,
            kind: pad::Kind::Xbox,
        };
        cx.update(|window, cx| pad::press(start, window, cx));
        cx.run_until_parked();
        assert!(screen(&root, cx).starts_with("section="));
    }

    #[gpui::test]
    fn from_the_list_of_files_it_goes_back_to_the_list(cx: &mut TestAppContext) {
        let folder = std::env::temp_dir().join(format!("blit-root-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let start = Start::Folder(folder.clone());
        let (root, cx) = cx.add_window_view(|window, cx| Root::new(start, None, window, cx));
        cx.run_until_parked();
        cx.simulate_keystrokes(SETTINGS_KEY);
        assert!(screen(&root, cx).starts_with("section="));
        cx.simulate_keystrokes("escape");
        assert_eq!(screen(&root, cx), "files");
        // And the keys are the list's again: the one for settings is a controller's there.
        let start = pad::Press {
            button: pad::Button::Start,
            kind: pad::Kind::Xbox,
        };
        cx.update(|window, cx| pad::press(start, window, cx));
        cx.run_until_parked();
        assert!(screen(&root, cx).starts_with("section="));
        std::fs::remove_dir_all(&folder).ok();
    }
}
