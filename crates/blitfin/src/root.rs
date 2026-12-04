//! What the window shows: signing in, then the grid, and the player over it while something
//! plays.

use crate::{
    args::ServerArgs,
    browse::{self, Browse, Play},
    server::{Connection, Playing},
};
use app::{Back, Check, PlayerOptions, PlayerView};
use domain::MediaItem;
use gpui::{App, Context, Entity, Subscription, Window, div, prelude::*, rgb};

enum Screen {
    Connecting,
    /// Nothing can go on; this says why.
    Failed(String),
    Browsing,
    Playing {
        player: Entity<PlayerView>,
        /// The ear for the player's wish to be left.
        _left: Subscription,
    },
}

pub(crate) struct Root {
    screen: Screen,
    /// For the line shown while signing in.
    address: String,
    connection: Option<Connection>,
    /// Kept while something plays, so that coming back finds the grid where it was.
    browse: Option<(Entity<Browse>, Subscription)>,
    /// A scripted run: what plays makes no sound.
    scripted: bool,
    /// Waits for the last word to the server when the program ends.
    _on_quit: Option<Subscription>,
}

impl Root {
    pub(crate) fn new(
        args: ServerArgs,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        browse::bind_keys(cx);
        let scripted = check.is_some();
        if let Some(check) = check {
            let this = cx.weak_entity();
            check.start(window, cx, move |_, cx| {
                this.update(cx, |this, cx| this.check(cx)).unwrap_or(false)
            });
        }
        let address = args.address.clone();
        cx.spawn_in(window, async move |this, cx| {
            let connection = Connection::open(&args).await;
            // With a name on the command line, that is played; the grid is one step back.
            let wanted = match (&connection, args.item) {
                (Ok(connection), Some(name)) => Some(connection.find(Some(name)).await),
                _ => None,
            };
            this.update_in(cx, |this, window, cx| {
                match (connection, wanted) {
                    (Ok(connection), wanted) => {
                        this.connected(connection, cx);
                        match wanted {
                            Some(Ok(item)) => this.play(item, window, cx),
                            Some(Err(problem)) => this.screen = Screen::Failed(problem),
                            None => this.browse(window, cx),
                        }
                    }
                    (Err(problem), _) => this.screen = Screen::Failed(problem),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            screen: Screen::Connecting,
            address,
            connection: None,
            browse: None,
            scripted,
            _on_quit: None,
        }
    }

    fn connected(&mut self, connection: Connection, cx: &mut Context<Self>) {
        // A player that goes tells the server so on its way out; this waits for that to have
        // been sent. It is the program's observer, not this view's: when the window was
        // closed, the view is gone by now and the player has said its piece already. When the
        // program is quit with the window open, the player is still there and is stopped here.
        let (last_words, this) = (connection.clone(), cx.weak_entity());
        self._on_quit = Some(App::on_app_quit(cx, move |cx| {
            if let Some(this) = this.upgrade() {
                this.update(cx, |this, cx| {
                    if let Screen::Playing { player, .. } = &this.screen {
                        player.update(cx, |player, _| player.stop());
                    }
                });
            }
            last_words.finish();
            async {}
        }));
        self.connection = Some(connection);
    }

    /// Shows the grid, making it the first time.
    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let (browse, _) = self.browse.get_or_insert_with(|| {
            let browse = cx.new(|cx| Browse::new(connection, cx));
            let picked = cx.subscribe_in(&browse, window, |this, _, Play(item), window, cx| {
                this.play(item.clone(), window, cx);
            });
            (browse, picked)
        });
        let keyboard = browse.read(cx).focus_handle();
        window.focus(&keyboard, cx);
        self.screen = Screen::Browsing;
        cx.notify();
    }

    fn play(&mut self, item: MediaItem, window: &mut Window, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        let options = PlayerOptions {
            scripted: self.scripted,
            can_go_back: true,
        };
        let source = Box::new(Playing::new(connection, item));
        let player = cx.new(|cx| PlayerView::new(source, options, window, cx));
        let left = cx.subscribe_in(&player, window, |this, _, _: &Back, window, cx| {
            // Dropping the player ends playback and tells the server where it stopped.
            this.browse(window, cx);
            // Where the user left off has just changed.
            if let Some((browse, _)) = &this.browse {
                browse.update(cx, |browse, cx| browse.reload(cx));
            }
        });
        self.screen = Screen::Playing {
            player,
            _left: left,
        };
        cx.notify();
    }

    /// A scripted run's verdict: prints what the window shows and how that is going. True if
    /// what plays moved, or if the grid has something in it, and nothing went wrong.
    fn check(&mut self, cx: &mut Context<Self>) -> bool {
        let passed = match &self.screen {
            Screen::Connecting => {
                println!("check: screen=connecting");
                false
            }
            Screen::Failed(problem) => {
                println!("check: screen=failed problem={problem:?}");
                false
            }
            Screen::Browsing => {
                let summary = self.browse.as_ref().map(|(browse, _)| {
                    let (items, posters, selected, problem) = browse.read(cx).summary();
                    println!(
                        "check: screen=browse items={items} posters={posters} selected={selected:?} problem={problem:?}"
                    );
                    items > 0 && problem.is_none()
                });
                summary.unwrap_or(false)
            }
            Screen::Playing { player, .. } => player.update(cx, |player, _| player.check()),
        };
        // Nothing runs after this: what is on its way to the server is waited for here.
        if let Some(connection) = &self.connection {
            connection.finish();
        }
        passed
    }
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let line = |text: String, colour: u32| {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(0x0b0f19))
                .text_color(rgb(colour))
                .child(text)
        };
        // Each screen paints its own background: under the player there must be none where
        // the picture shows through the window.
        let screen = match &self.screen {
            Screen::Connecting => {
                line(format!("connecting to {}", self.address), 0x9ca3af).into_any_element()
            }
            Screen::Failed(problem) => line(problem.clone(), 0xfca5a5).into_any_element(),
            Screen::Browsing => match &self.browse {
                Some((browse, _)) => browse.clone().into_any_element(),
                None => line(String::new(), 0x9ca3af).into_any_element(),
            },
            Screen::Playing { player, .. } => player.clone().into_any_element(),
        };
        div().size_full().child(screen)
    }
}
