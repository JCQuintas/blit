//! What the window shows: signing in, then the grid, and the player over it while something
//! plays.

use crate::{
    args::ServerArgs,
    browse::{self, Browse, Leave, Play, Together},
    kept, nearby,
    remote::Heard,
    server::{self, ByCode, Connection, GroupCall, Listed, Playing, Refused},
    settings,
    sign_in::{self, Filled, SignInForm},
    together::{self, Watching},
};
use app::parts::{self, Fill, Mark};
use app::settings::{Left, Settings};
use app::{
    Back, Check, Company, Finished, GroupWish, Icon, PlayerOptions, PlayerView, Request, legend,
    pad, size, size::sized, theme,
};
use domain::{ItemId, MediaItem, MediaKind, QueueItem};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Context, Entity, FocusHandle, FontWeight, KeyBinding, Keystroke, MenuItem, Modifiers,
    Subscription, Task, Window, actions, div, prelude::*, rgb,
};
use jellyfin::{GroupMessage, ItemQuery, PlayOrder, Refusal, RemoteCommand, RemoteKey};
use player::{CommandSource, GroupAuthority, LocalAuthority, PlaybackCommand, TrackKind};
use std::time::Duration;
use web_time::Instant;

actions!(
    root,
    [
        /// From the screen that says what was asked for could not be played, on to home.
        GoOn,
        /// To everything there is to set (docs/decisions/0073).
        OpenSettings
    ]
);

/// The key for that, from anywhere at the grid: the one a Mac's programs have for their
/// settings, and its like elsewhere.
const SETTINGS_KEY: &str = if cfg!(target_os = "macos") {
    "cmd-,"
} else {
    "ctrl-,"
};

/// The key context of that screen.
const FAILED: &str = "Failed";
/// How often at most the key that goes back is pressed for one going back of a browser's,
/// and how long after one the next comes.
const BACK_PRESSES: usize = 8;
const BACK_APART: Duration = Duration::from_millis(80);

enum Screen {
    Connecting,
    /// Nobody is signed in, or the server would not have them: the form asks.
    SigningIn {
        form: Entity<SignInForm>,
        /// The ears for the form being sent off, for a code being asked for, and for its
        /// being given up.
        _heard: [Subscription; 3],
    },
    /// On the way out: the server is being told.
    SigningOut,
    /// Nothing can go on; this says why.
    Failed(String),
    Browsing,
    /// What there is to set, over the grid, which is come back to.
    Settings {
        view: Entity<Settings>,
        _left: Subscription,
    },
    Playing {
        player: Entity<PlayerView>,
        /// What its source knows of the items it plays, to add to.
        listed: Listed,
        /// It plays what a group plays, and does what the group says
        /// (docs/decisions/0071).
        with_group: bool,
        /// The ears for the player's wish to be left, for its being done, and for the wish
        /// to leave the group it plays with.
        _left: [Subscription; 3],
    },
}

pub(crate) struct Root {
    screen: Screen,
    /// For the line shown while signing in, when the command line named the server.
    address: Option<String>,
    connection: Option<Connection>,
    /// Kept while something plays, so that coming back finds the grid where it was.
    browse: Option<(Entity<Browse>, [Subscription; 3])>,
    /// The group this user watches with (docs/decisions/0071).
    watching: Option<Watching>,
    /// Where what is asked of the server about a group goes, and what asks it: one thing
    /// after the other, in the order it came up.
    group_calls: Option<(mpsc::UnboundedSender<GroupCall>, Task<()>)>,
    /// A scripted run: what plays makes no sound.
    scripted: bool,
    /// What the command line asked to be played at once, by part of its name.
    wanted: Option<String>,
    max_bitrate: Option<u32>,
    /// A code is on screen and the server is asked now and then whether it has been let in.
    /// Dropping it ends the asking.
    by_code: Option<Task<()>>,
    /// Waits for the last word to the server when the program ends.
    _on_quit: Option<Subscription>,
    /// Hears what other clients ask of this one. Dropping it ends the listening.
    _remote: Option<Task<()>>,
    /// What another client sent to be told to whoever watches, its heading and its text,
    /// and the wait until it goes.
    said: Option<(String, String, Task<()>)>,
    /// What has the keys while the screen says that something failed.
    failed: FocusHandle,
}

/// How long a message stays that does not say, and the least and the most that one may ask.
const SAID_FOR: Duration = Duration::from_secs(6);
const SAID_AT_LEAST: Duration = Duration::from_secs(2);
const SAID_AT_MOST: Duration = Duration::from_secs(60);

/// How often the server's time is taken while this user is in a group, and how soon the
/// first few times: the best of several is gone by.
const TIME_TAKEN_EVERY: Duration = Duration::from_secs(60);
const TIME_TAKEN_AT_FIRST: (usize, Duration) = (3, Duration::from_secs(1));

/// What is said over the screen about a group goes under this.
const TOGETHER: &str = "Watching together";

impl Root {
    pub(crate) fn new(
        args: ServerArgs,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        app::field::bind_keys(cx);
        browse::bind_keys(cx);
        sign_in::bind_keys(cx);
        app::settings::bind_keys(cx);
        cx.bind_keys([KeyBinding::new(SETTINGS_KEY, OpenSettings, None)]);
        // Where a program's settings are looked for on a Mac: under its name in the menu bar.
        app::menu_bar(
            "Blitfin",
            vec![MenuItem::action("Settings…", OpenSettings)],
            Vec::new(),
            cx,
        );
        match kept::values() {
            Ok(values) => size::keep(values, cx),
            Err(problem) => log::warn!("the sizes will not be kept: {problem}"),
        }
        match kept::values() {
            Ok(values) => app::sound::keep(values, cx),
            Err(problem) => log::warn!("how loud it is will not be kept: {problem}"),
        }
        match kept::values() {
            Ok(values) => app::subtitles::keep(values, cx),
            Err(problem) => log::warn!("how subtitles look will not be kept: {problem}"),
        }
        // Any of them leads on from what failed: there is one thing to do there.
        cx.bind_keys(
            ["enter", "escape", "padaccept", "padback"]
                .map(|key| KeyBinding::new(key, GoOn, Some(FAILED))),
        );
        let scripted = check.is_some();
        if let Some(check) = check {
            let this = cx.weak_entity();
            check.start(window, cx, move |_, cx| {
                this.update(cx, |this, cx| this.check(cx)).unwrap_or(false)
            });
        }
        let address = args.who.as_ref().map(|(address, _)| address.clone());
        let mut this = Self {
            screen: Screen::Connecting,
            address,
            connection: None,
            browse: None,
            watching: None,
            group_calls: None,
            scripted,
            wanted: args.item.clone(),
            max_bitrate: args.max_bitrate,
            by_code: None,
            _on_quit: None,
            _remote: None,
            said: None,
            failed: cx.focus_handle(),
        };
        this.connect(args, window, cx);
        // A browser's own way back goes back in here (docs/decisions/0089): the key for
        // it once for each step, and no more often than could be steps, since a press may
        // only put away what no step was counted for.
        let (went, mut heard) = mpsc::unbounded();
        platform::back::hear(move |to| {
            let _ = went.unbounded_send(to);
        });
        cx.spawn_in(window, async move |this, cx| {
            while let Some(to) = heard.next().await {
                for _ in 0..BACK_PRESSES {
                    let pressed = cx.update(|window, cx| {
                        let deeper = this
                            .read_with(cx, |this, cx| this.depth(cx) > to)
                            .unwrap_or(false);
                        if let (true, Ok(key)) = (deeper, Keystroke::parse("escape")) {
                            window.dispatch_keystroke(key, cx);
                        }
                        deeper
                    });
                    if !pressed.unwrap_or(false) {
                        break;
                    }
                    // What a press brings about may take a moment: the player hears
                    // from the browser that the whole screen is no longer its own.
                    cx.background_executor().timer(BACK_APART).await;
                }
                // Where that ended up, should it be elsewhere: forward leads nowhere.
                let _ = this.read_with(cx, |this, cx| platform::back::deep(this.depth(cx)));
            }
        })
        .detach();
        this
    }

    /// How many steps in from its first screen the user is: what a browser's own way
    /// back goes through one at a time (docs/decisions/0089).
    fn depth(&self, cx: &App) -> usize {
        let grid = || {
            let browse = self.browse.as_ref();
            browse.map_or(0, |(browse, _)| browse.read(cx).depth())
        };
        match &self.screen {
            Screen::SigningIn { form, .. } => form.read(cx).depth(),
            Screen::Browsing => grid(),
            Screen::Settings { view, .. } => grid() + 1 + view.read(cx).depth(),
            Screen::Playing { .. } => grid() + 1,
            Screen::Connecting | Screen::SigningOut | Screen::Failed(_) => 0,
        }
    }

    /// Signs in as `args` say and goes on from there: to what the command line asked to be
    /// played, else to the grid; or to the form, when it did not work.
    fn connect(&mut self, args: ServerArgs, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            let connection = Connection::open(&args).await;
            // With a name on the command line, that is played; the grid is one step back.
            let wanted = match (&connection, args.item) {
                (Ok(connection), Some(name)) => Some(connection.find(Some(name)).await),
                _ => None,
            };
            this.update_in(cx, |this, window, cx| {
                this.arrive(connection, wanted, window, cx);
            })
            .ok();
        })
        .detach();
    }

    /// Asks the server at `address` for a code to sign in with, has the form show it, and
    /// goes on as [`Root::connect`] does once somebody signed in elsewhere has let it in.
    fn connect_by_code(
        &mut self,
        address: String,
        form: &Entity<SignInForm>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (item, limit, scripted) = (self.wanted.clone(), self.max_bitrate, self.scripted);
        let form = form.downgrade();
        self.by_code = Some(cx.spawn_in(window, async move |this, cx| {
            let connection = async {
                let waiting = ByCode::ask(&address, limit).await?;
                if scripted {
                    // For whoever drives the run to let it in. It is on screen as well.
                    println!("check: code={}", waiting.code());
                }
                let code = waiting.code().to_owned();
                form.update(cx, |form, cx| form.show_code(code, cx)).ok();
                waiting.admitted().await
            }
            .await;
            let connection = connection.map_err(|problem| Refused {
                who: Some((address, String::new())),
                problem: Some(problem),
            });
            let wanted = match (&connection, item) {
                (Ok(connection), Some(name)) => Some(connection.find(Some(name)).await),
                _ => None,
            };
            this.update_in(cx, |this, window, cx| {
                this.arrive(connection, wanted, window, cx);
            })
            .ok();
        }));
    }

    /// Goes on from a sign-in that worked: to what the command line asked to be played, else
    /// to the grid. From one that did not, to the form.
    fn arrive(
        &mut self,
        connection: Result<Connection, Refused>,
        wanted: Option<Result<MediaItem, String>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (connection, wanted) {
            (Ok(connection), wanted) => {
                self.connected(connection, window, cx);
                match wanted {
                    Some(Ok(item)) => self.play(vec![item], 0, window, cx),
                    Some(Err(problem)) => {
                        self.screen = Screen::Failed(problem);
                        window.focus(&self.failed, cx);
                    }
                    None => self.browse(window, cx),
                }
            }
            (Err(refused), _) => self.ask(refused, window, cx),
        }
        cx.notify();
    }

    /// Shows the form, with what was tried filled in and what went wrong said; or, if it is
    /// showing, hands it back to the user with what went wrong this time.
    fn ask(&mut self, refused: Refused, window: &mut Window, cx: &mut Context<Self>) {
        if let Screen::SigningIn { form, .. } = &self.screen {
            let problem = refused.problem.unwrap_or_default();
            form.update(cx, |form, cx| form.refused(problem, cx));
            return;
        }
        let (address, user) = refused.who.unwrap_or_default();
        let whom = nearby::whom(self.scripted);
        let form = cx.new(|cx| {
            let mut form = SignInForm::new(&address, &user, cx);
            if let Some(problem) = refused.problem {
                form.refused(problem, cx);
            }
            // Servers on the network are offered as they answer.
            if let Some(whom) = whom {
                form.look_nearby(whom, cx);
            }
            form
        });
        // Who signed in from here before is offered too, to go back to.
        let offering = form.downgrade();
        cx.spawn(async move |_, cx| match server::kept_sign_ins().await {
            Ok(kept) => {
                offering.update(cx, |form, cx| form.offer(kept, cx)).ok();
            }
            Err(problem) => log::warn!("who signed in before could not be read: {problem}"),
        })
        .detach();
        let filled = cx.subscribe_in(&form, window, |this, _, filled: &Filled, window, cx| {
            let args = ServerArgs {
                who: Some((filled.address.clone(), filled.user.clone())),
                password: Some(filled.password.clone()),
                item: this.wanted.clone(),
                max_bitrate: this.max_bitrate,
            };
            this.connect(args, window, cx);
        });
        let by_code = cx.subscribe_in(
            &form,
            window,
            |this, form, asked: &sign_in::ByCode, window, cx| {
                this.connect_by_code(asked.address.clone(), form, window, cx);
            },
        );
        let cancelled = cx.subscribe(&form, |this, _, _: &sign_in::Cancelled, _| {
            this.by_code = None;
        });
        let keyboard = form.read(cx).focus_handle();
        window.focus(&keyboard, cx);
        self.screen = Screen::SigningIn {
            form,
            _heard: [filled, by_code, cancelled],
        };
    }

    fn connected(&mut self, connection: Connection, window: &mut Window, cx: &mut Context<Self>) {
        let mut asked = connection.listen();
        self._remote = Some(cx.spawn_in(window, async move |this, cx| {
            while let Some(heard) = asked.next().await {
                let heard = this.update_in(cx, |this, window, cx| match heard {
                    Heard::Asked(command) => this.remote(command, window, cx),
                    Heard::Group(said) => this.group_said(said, window, cx),
                    Heard::Changed => this.changed(cx),
                });
                if heard.is_err() {
                    break;
                }
            }
        }));
        // What is asked of the server about a group is asked one thing after the other:
        // that an item ended has to get there before the word that the next is ready.
        let (calls, mut to_make) = mpsc::unbounded::<GroupCall>();
        let asking = connection.clone();
        let making = cx.spawn(async move |this, cx| {
            while let Some(call) = to_make.next().await {
                let by_hand = call.by_hand();
                let Err(problem) = asking.group(call).await else {
                    continue;
                };
                if !by_hand {
                    log::warn!("the group was not told something: {problem}");
                    continue;
                }
                let said = this.update(cx, |this, cx| {
                    this.say(TOGETHER.to_owned(), browse::plainly(&problem), None, cx);
                });
                if said.is_err() {
                    break;
                }
            }
        });
        self.group_calls = Some((calls, making));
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
                    // A group is not left waiting for somebody who went.
                    if this.watching.take().is_some() {
                        last_words.leave_group();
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
        let scripted = self.scripted;
        let (browse, _) = self.browse.get_or_insert_with(|| {
            let browse = cx.new(|cx| Browse::new(connection, cx));
            if scripted {
                // Said when the grid first has something to pick, for whoever measures how
                // long that took.
                let mut said = false;
                cx.observe(&browse, move |_, browse, cx| {
                    if !said && browse.read(cx).card_count() > 0 {
                        said = true;
                        println!("check: first items");
                    }
                })
                .detach();
            }
            let picked = cx.subscribe_in(&browse, window, |this, _, picked: &Play, window, cx| {
                this.play(picked.items.clone(), picked.start, window, cx);
            });
            let leaving =
                cx.subscribe_in(
                    &browse,
                    window,
                    |this, _, how: &Leave, window, cx| match how {
                        Leave::SignOut => this.sign_out(window, cx),
                        Leave::Switch => this.switch(window, cx),
                        Leave::Settings => this.settings(window, cx),
                    },
                );
            let together =
                cx.subscribe_in(&browse, window, |this, _, asked: &Together, window, cx| {
                    this.together(asked.clone(), window, cx)
                });
            (browse, [picked, leaving, together])
        });
        let keyboard = browse.read(cx).focus_handle();
        window.focus(&keyboard, cx);
        self.screen = Screen::Browsing;
        self.show_watching(cx);
        cx.notify();
    }

    /// Shows what there is to set, from the grid, which leaving it goes back to.
    fn settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Screen::Browsing, Some(connection)) = (&self.screen, self.connection.clone()) else {
            return;
        };
        let view = cx.new(|cx| settings::new(connection, cx));
        let left = cx.subscribe_in(&view, window, |this, _, _: &Left, window, cx| {
            this.browse(window, cx);
        });
        window.focus(&view.read(cx).focus_handle(), cx);
        self.screen = Screen::Settings { view, _left: left };
        cx.notify();
    }

    /// Asks the server for something about a group, after what was asked before.
    fn call(&self, call: GroupCall) {
        if let Some((calls, _)) = &self.group_calls {
            let _ = calls.unbounded_send(call);
        }
    }

    /// Has the grid show the group this user is in, as it is now, and the player that
    /// plays what the group plays.
    fn show_watching(&mut self, cx: &mut Context<Self>) {
        let shown = self.watching.as_ref().map(Watching::shown);
        if let Screen::Playing {
            player,
            with_group: true,
            ..
        } = &self.screen
        {
            let me = self
                .connection
                .as_ref()
                .map(|connection| connection.who().1);
            let company = shown.as_ref().map(|shown| Company {
                name: shown.name.clone(),
                with: shown.with(&me.unwrap_or_default()),
                members: shown.members.len(),
                order: shown
                    .order
                    .map(|(shuffled, repeat)| (shuffled, together::repeat_mode(repeat))),
            });
            player.update(cx, |player, cx| player.set_company(company, cx));
        }
        if let Some((browse, _)) = &self.browse {
            browse.update(cx, |browse, cx| browse.set_watching(shown, cx));
        }
    }

    /// Whoever sat here is gone, and with them the group they watched with: the server is
    /// told, since the sign-in may stay.
    fn forget_group(&mut self) {
        if self.watching.take().is_some()
            && let Some(connection) = &self.connection
        {
            connection.leave_group();
        }
        self.group_calls = None;
    }

    /// Does what the user asked for about watching together.
    fn together(&mut self, asked: Together, window: &mut Window, cx: &mut Context<Self>) {
        match asked {
            Together::Start => {
                let user = self
                    .connection
                    .as_ref()
                    .map(|connection| connection.who().1);
                let name = together::group_name(&user.unwrap_or_default());
                self.call(GroupCall::Start(name));
            }
            Together::Join(group) => self.call(GroupCall::Join(group)),
            Together::Leave => self.call(GroupCall::Leave),
            Together::Rejoin => {
                if let Some(watching) = &mut self.watching {
                    watching.following = true;
                }
                self.call(GroupCall::Follow(true));
                self.play_with_group(false, window, cx);
                self.show_watching(cx);
            }
            Together::Add { item, name, next } => {
                self.call(GroupCall::Add {
                    items: vec![item],
                    next,
                });
                let said = if next { "Plays next" } else { "Plays last" };
                self.say(said.to_owned(), name, None, cx);
            }
            Together::Shuffle(shuffled) => self.call(GroupCall::Shuffle(shuffled)),
            Together::Repeat(repeat) => self.call(GroupCall::Repeat(repeat)),
        }
    }

    /// What the server said to this member of a group.
    fn group_said(&mut self, said: GroupMessage, window: &mut Window, cx: &mut Context<Self>) {
        match said {
            GroupMessage::Joined(group) => {
                let Some(connection) = self.connection.clone() else {
                    return;
                };
                let me = connection.who().1;
                // The server's time, at once and then now and then: a clock drifts, and
                // the best of several takings is the one gone by.
                let timing = cx.spawn(async move |_, cx| {
                    let (soon, short) = TIME_TAKEN_AT_FIRST;
                    let mut taken = 0;
                    loop {
                        if let Err(problem) = connection.take_time().await {
                            log::warn!("the server's time could not be taken: {problem}");
                        }
                        let wait = if taken < soon {
                            short
                        } else {
                            TIME_TAKEN_EVERY
                        };
                        taken = soon.min(taken + 1);
                        cx.background_executor().timer(wait).await;
                    }
                });
                let watching = Watching {
                    group,
                    queue: None,
                    told: None,
                    following: true,
                    known: Vec::new(),
                    _timing: timing,
                };
                self.say(TOGETHER.to_owned(), watching.shown().with(&me), None, cx);
                self.watching = Some(watching);
            }
            GroupMessage::Left => {
                if self.watching.take().is_some() {
                    self.say(
                        TOGETHER.to_owned(),
                        "You left the group.".to_owned(),
                        None,
                        cx,
                    );
                }
                self.play_alone(cx);
            }
            GroupMessage::MemberJoined(name) => {
                let Some(watching) = &mut self.watching else {
                    return;
                };
                if !watching.group.members.contains(&name) {
                    watching.group.members.push(name.clone());
                }
                self.say(format!("{name} joined"), String::new(), None, cx);
            }
            GroupMessage::MemberLeft(name) => {
                let Some(watching) = &mut self.watching else {
                    return;
                };
                watching.group.members.retain(|member| *member != name);
                self.say(format!("{name} left"), String::new(), None, cx);
            }
            GroupMessage::State(state) => {
                if let Some(watching) = &mut self.watching {
                    watching.group.state = state;
                }
            }
            GroupMessage::Queue(queue) => {
                let Some(watching) = &mut self.watching else {
                    return;
                };
                watching.queue = Some(queue);
                if watching.following {
                    self.play_with_group(false, window, cx);
                }
            }
            GroupMessage::Command(command) => {
                // Kept by one who does not watch too: it says where the group is.
                if let Some(watching) = &mut self.watching {
                    watching.told = Some(command);
                }
                let Screen::Playing {
                    player,
                    with_group: true,
                    ..
                } = &self.screen
                else {
                    return;
                };
                // The moment by this machine's clock; at once, should the server's time
                // not be known, which it is by the time anything plays.
                let at = self.connection.as_ref();
                let at = at.and_then(|connection| connection.local(command.at));
                let told = together::told(&command, at.unwrap_or_else(Instant::now));
                player.update(cx, |player, cx| {
                    player.request(Request::Command(told), CommandSource::SyncPlay, cx);
                });
            }
            GroupMessage::Refused(why) => {
                let said = together::refused(why).to_owned();
                self.say(TOGETHER.to_owned(), said, None, cx);
                match why {
                    // It will not play here, so nobody is to wait for it.
                    Refusal::NoAccess => {
                        if let Some(watching) = &mut self.watching {
                            watching.following = false;
                        }
                        self.call(GroupCall::Follow(false));
                    }
                    Refusal::NotInGroup | Refusal::GroupGone => {
                        self.watching = None;
                        self.play_alone(cx);
                    }
                }
            }
        }
        self.show_watching(cx);
    }

    /// What plays goes on without a group: its player does what is asked of it here again.
    fn play_alone(&mut self, cx: &mut Context<Self>) {
        if let Screen::Playing {
            player, with_group, ..
        } = &mut self.screen
            && std::mem::take(with_group)
        {
            player.update(cx, |player, cx| {
                player.set_authority(Box::new(LocalAuthority));
                player.set_company(None, cx);
            });
        }
    }

    /// This member no longer watches what the group plays: nobody waits for it from here
    /// on, and there is a way back in the list about the group.
    fn stop_watching(&mut self, cx: &mut Context<Self>) {
        let with_group = matches!(
            self.screen,
            Screen::Playing {
                with_group: true,
                ..
            }
        );
        let watching = self.watching.as_mut();
        if let Some(watching) = watching.filter(|watching| with_group && watching.following) {
            watching.following = false;
            self.call(GroupCall::Follow(false));
            self.show_watching(cx);
        }
    }

    /// Plays what the group plays, where the group is in it: in the player that is open
    /// for the group, or in one opened for it. `asked` says that the server was asked
    /// about the items it had said nothing of, which is done once.
    fn play_with_group(&mut self, asked: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(connection), Some(watching)) = (self.connection.clone(), &self.watching) else {
            return;
        };
        let Some(queue) = watching.queue.clone() else {
            return;
        };
        let known = |item: &&ItemId| watching.known.iter().any(|known| known.id == **item);
        let items = queue.entries.iter().map(|(_, item)| item);
        let unknown: Vec<ItemId> = items.filter(|item| !known(item)).cloned().collect();
        if !unknown.is_empty() && !asked {
            let asking = connection.items(ItemQuery {
                ids: unknown,
                ..ItemQuery::default()
            });
            cx.spawn_in(window, async move |this, cx| {
                let found = asking.await;
                this.update_in(cx, |this, window, cx| {
                    match (found, &mut this.watching) {
                        (Ok(page), Some(watching)) => watching.know(page.items),
                        (Ok(_), None) => {}
                        (Err(problem), _) => {
                            log::warn!("what the group plays could not be asked about: {problem}");
                        }
                    }
                    this.play_with_group(true, window, cx);
                })
                .ok();
            })
            .detach();
            return;
        }
        // Nothing where nothing plays, or where it is nothing this user may see.
        let Some((entries, mut items, start)) = together::to_play(&queue, &watching.known) else {
            return;
        };
        let told = watching.told.as_ref();
        let from = together::where_now(&queue, told, connection.server_now());
        // How the group goes on is the player's to know too: at an item's end it stays
        // for what is to come, and is over where nothing is.
        let repeat = PlaybackCommand::SetRepeat(together::repeat_mode(queue.repeat));
        let repeat = Request::Command(repeat);
        // That it begins is said once: the same queue looked at again, as by one who
        // comes back to the group, starts nothing over.
        if let Some(Watching {
            queue: Some(kept), ..
        }) = &mut self.watching
        {
            kept.anew = false;
        }
        if let Screen::Playing {
            player,
            listed,
            with_group: true,
            ..
        } = &self.screen
        {
            let mut listed = listed.borrow_mut();
            let new = |item: &MediaItem| !listed.iter().any(|known| known.id == item.id);
            let new: Vec<MediaItem> = items.into_iter().filter(new).collect();
            listed.extend(new);
            drop(listed);
            player.update(cx, |player, cx| {
                player.play_as_told(entries, start, from, queue.anew, cx);
                player.request(repeat, CommandSource::SyncPlay, cx);
            });
            return;
        }
        // A player of the group's: it starts nothing by itself, and what is asked of it
        // goes to the group.
        items[start].user_data.resume_position = from;
        let options = PlayerOptions {
            scripted: self.scripted,
            can_go_back: true,
            told_what: true,
        };
        let source = Playing::new(connection, items, start);
        let listed = source.listed();
        let player = cx.new(|cx| PlayerView::new(Box::new(source), options, window, cx));
        let calls = self.group_calls.as_ref().map(|(calls, _)| calls.clone());
        player.update(cx, |player, cx| {
            if let Some(calls) = calls {
                let authority = GroupAuthority::new(move |ask| {
                    let _ = calls.unbounded_send(GroupCall::Ask(ask));
                });
                player.set_authority(Box::new(authority));
            }
            player.play_as_told(entries, start, from, false, cx);
            player.request(repeat, CommandSource::SyncPlay, cx);
        });
        self.show_player(player, listed, true, window, cx);
    }

    /// Leaves the grid for the form with the sign-in still kept: somebody else signs in, or
    /// is gone back to, and this one can be gone back to as well.
    fn switch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.forget_group();
        let Some(connection) = self.connection.take() else {
            return;
        };
        (self.browse, self._remote, self._on_quit) = (None, None, None);
        let nobody = Refused {
            who: Some(connection.who()),
            problem: None,
        };
        // Not the grid any more, so that the form is made anew.
        self.screen = Screen::SigningOut;
        self.ask(nobody, window, cx);
        cx.notify();
    }

    /// Ends the sign-in, here and on the server, and offers the form to sign in again.
    fn sign_out(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(connection) = self.connection.take() else {
            return;
        };
        // Nothing of the old sign-in stays: not the grid, not the ear for other clients,
        // not the group, which the server ends this user's part in with the sign-in.
        (self.browse, self._remote, self._on_quit) = (None, None, None);
        (self.watching, self.group_calls) = (None, None);
        self.screen = Screen::SigningOut;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let who = connection.sign_out().await;
            this.update_in(cx, |this, window, cx| {
                let nobody = Refused {
                    who: Some(who),
                    problem: None,
                };
                this.ask(nobody, window, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Plays `items` one after the other, starting with `items[start]`.
    fn play(
        &mut self,
        items: Vec<MediaItem>,
        start: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(connection) = self.connection.clone() else {
            return;
        };
        // Picked by somebody in a group: the group plays it, and this member with it. It
        // comes back from the server as what the group plays, for everybody alike.
        if let Some(watching) = &mut self.watching {
            let first = items.get(start);
            let from = first.map(|item| item.user_data.resume_position);
            let ids: Vec<ItemId> = items.iter().map(|item| item.id.clone()).collect();
            watching.know(items);
            if !std::mem::replace(&mut watching.following, true) {
                self.call(GroupCall::Follow(true));
            }
            self.call(GroupCall::Play {
                items: ids,
                start,
                from: from.unwrap_or_default(),
            });
            return self.show_watching(cx);
        }
        let options = PlayerOptions {
            scripted: self.scripted,
            can_go_back: true,
            ..PlayerOptions::default()
        };
        let source = Playing::new(connection, items, start);
        let listed = source.listed();
        let player = cx.new(|cx| PlayerView::new(Box::new(source), options, window, cx));
        self.show_player(player, listed, false, window, cx);
    }

    /// Shows a player, and hears when it is to be left.
    fn show_player(
        &mut self,
        player: Entity<PlayerView>,
        listed: Listed,
        with_group: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Left by whoever sits here: a group they watch with goes on without them.
        let left = cx.subscribe_in(&player, window, |this, _, _: &Back, window, cx| {
            this.stop_watching(cx);
            this.leave_player(window, cx);
        });
        // When the last of them has played, there is nothing to look at here.
        let done = cx.subscribe_in(&player, window, |this, _, _: &Finished, window, cx| {
            this.leave_player(window, cx);
        });
        // The group is left from the player, which plays on: the server says when that is
        // done, and the player is its own again then.
        // And so is how the group plays, which the player's list about it asks for.
        let alone = cx.subscribe(&player, |this, _, wish: &GroupWish, _| {
            this.call(match *wish {
                GroupWish::Leave => GroupCall::Leave,
                GroupWish::Shuffle(shuffled) => GroupCall::Shuffle(shuffled),
                GroupWish::Repeat(mode) => GroupCall::Repeat(together::group_repeat(mode)),
            });
        });
        self.screen = Screen::Playing {
            player,
            listed,
            with_group,
            _left: [left, done, alone],
        };
        self.show_watching(cx);
        cx.notify();
    }

    /// The server says that what it has changed, or what the user has seen of it. The
    /// grid asks again for what it shows; behind a player it does so anyway once the
    /// player is left.
    fn changed(&mut self, cx: &mut Context<Self>) {
        if let (Screen::Browsing, Some((browse, _))) = (&self.screen, &self.browse) {
            browse.update(cx, |browse, cx| browse.changed(cx));
        }
    }

    /// Back from the player to the grid.
    fn leave_player(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Dropping the player ends playback and tells the server where it stopped.
        self.browse(window, cx);
        // Where the user left off has just changed.
        if let Some((browse, _)) = &self.browse {
            browse.update(cx, |browse, cx| browse.reload(cx));
        }
    }

    /// Does what another client asked for. What only makes sense while something plays is
    /// dropped when nothing does.
    fn remote(&mut self, command: RemoteCommand, window: &mut Window, cx: &mut Context<Self>) {
        use PlaybackCommand as To;
        use RemoteCommand as Asked;
        let playing = matches!(self.screen, Screen::Playing { .. });
        let request = match command {
            Asked::ToggleFullscreen => return window.toggle_fullscreen(),
            Asked::Stop if playing => {
                self.stop_watching(cx);
                return self.leave_player(window, cx);
            }
            Asked::Stop => return,
            Asked::Key(key) => return self.remote_key(key, window, cx),
            Asked::Type(text) => return self.remote_text(&text, window, cx),
            Asked::Message {
                header,
                text,
                shown_for,
            } => return self.say(header, text, shown_for, cx),
            Asked::Rewind => Request::StepBack,
            Asked::FastForward => Request::StepForward,
            Asked::Play {
                items,
                first,
                start,
                order,
            } => return self.play_sent(items, first, start, order, window, cx),
            Asked::Pause => Request::Command(To::Pause),
            Asked::Unpause => Request::Command(To::Play),
            Asked::TogglePause => Request::Command(To::TogglePause),
            Asked::Seek(to) => Request::Command(To::Seek(to)),
            Asked::Next => Request::Command(To::Next),
            Asked::Previous => Request::Command(To::Previous),
            Asked::SetVolume(percent) => Request::Command(To::SetVolume(f32::from(percent) / 100.)),
            Asked::Mute => Request::Command(To::SetMuted(true)),
            Asked::Unmute => Request::Command(To::SetMuted(false)),
            Asked::VolumeUp => Request::VolumeUp,
            Asked::VolumeDown => Request::VolumeDown,
            Asked::ToggleMute => Request::ToggleMute,
            Asked::SetAudioStream(stream) => Request::Track(TrackKind::Audio, Some(stream)),
            Asked::SetSubtitleStream(stream) => Request::Track(TrackKind::Subtitle, stream),
        };
        if let Screen::Playing { player, .. } = &self.screen {
            player.update(cx, |player, cx| {
                player.request(request, CommandSource::RemoteSession, cx);
            });
        }
    }

    /// A key of another client's remote, pressed here as the key that does the same: at the
    /// grid and in the player, as a controller's buttons are. Not on the form, which is
    /// nobody's to fill in from afar.
    fn remote_key(&mut self, key: RemoteKey, window: &mut Window, cx: &mut Context<Self>) {
        let playing = matches!(self.screen, Screen::Playing { .. });
        if !playing && !matches!(self.screen, Screen::Browsing | Screen::Settings { .. }) {
            return;
        }
        let name = match key {
            RemoteKey::Up => "up",
            RemoteKey::Down => "down",
            RemoteKey::Left => "left",
            RemoteKey::Right => "right",
            RemoteKey::Select => "enter",
            RemoteKey::Back => "escape",
            RemoteKey::PageUp => "pageup",
            RemoteKey::PageDown => "pagedown",
            RemoteKey::Search => "/",
            // The list of what else there is to do has a controller's button, and no key.
            // In the player that button pauses, which nobody asking for a menu means.
            RemoteKey::Menu if playing => return,
            RemoteKey::Menu => "padstart",
        };
        match Keystroke::parse(name) {
            // After this view is done: the key may come back to it.
            Ok(key) => window.defer(cx, |window, cx| {
                window.dispatch_keystroke(key, cx);
            }),
            Err(problem) => log::error!("a remote's key is no key: {problem}"),
        }
    }

    /// Text another client sent to type, a key a character. At the grid only, where it goes
    /// into a search that is open: in the player every letter is a key that does something.
    fn remote_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.screen, Screen::Browsing) {
            return;
        }
        let keys: Vec<Keystroke> = text
            .chars()
            .map(|character| Keystroke {
                modifiers: Modifiers::default(),
                key: character.to_string(),
                key_char: Some(character.to_string()),
            })
            .collect();
        window.defer(cx, |window, cx| {
            for key in keys {
                window.dispatch_keystroke(key, cx);
            }
        });
    }

    /// Shows what another client sent to be told, over whatever the window shows, for as
    /// long as it asked within reason.
    fn say(
        &mut self,
        header: String,
        text: String,
        shown_for: Option<Duration>,
        cx: &mut Context<Self>,
    ) {
        let time = shown_for
            .unwrap_or(SAID_FOR)
            .clamp(SAID_AT_LEAST, SAID_AT_MOST);
        let gone = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(time).await;
            this.update(cx, |this, cx| {
                this.said = None;
                cx.notify();
            })
            .ok();
        });
        // A later one takes the place of an earlier one, whose wait ends with it.
        self.said = Some((header, text, gone));
        cx.notify();
    }

    /// Plays what another client sent: all of it, starting with the one it said, from where
    /// it said. Sent to play next or last while something plays, it is added to what plays;
    /// while nothing does, it plays now.
    // ponytail: all of them are asked about in one address. A list of thousands would make
    // that too long; ask in parts when somebody sends one. (A series, a playlist or a folder
    // sent as one id needs nothing here: the server opens it up before it passes it on.)
    fn play_sent(
        &mut self,
        items: Vec<ItemId>,
        first: usize,
        start: Duration,
        order: PlayOrder,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(connection), Some(wanted)) = (self.connection.clone(), items.get(first)) else {
            return;
        };
        let wanted = wanted.clone();
        let asking = connection.items(ItemQuery {
            ids: items.clone(),
            ..ItemQuery::default()
        });
        cx.spawn_in(window, async move |this, cx| {
            let found = asking.await.map(|page| in_order(&page.items, &items));
            this.update_in(cx, |this, window, cx| match found {
                Ok(found) if found.is_empty() => {
                    log::warn!("asked to play something the server does not list");
                }
                Ok(found) if order != PlayOrder::Now && this.add(&found, order, cx) => {}
                Ok(mut found) => {
                    let at = found.iter().position(|item| item.id == wanted);
                    let at = at.unwrap_or(0);
                    // From where the other client said, not from where the user left off.
                    found[at].user_data.resume_position = start;
                    this.play(found, at, window, cx);
                }
                Err(problem) => log::warn!("asked to play something, but: {problem}"),
            })
            .ok();
        })
        .detach();
    }

    /// Adds `items` to what plays, right after what plays now or at the end. False if
    /// nothing plays.
    fn add(&mut self, items: &[MediaItem], order: PlayOrder, cx: &mut Context<Self>) -> bool {
        let Screen::Playing { player, listed, .. } = &self.screen else {
            return false;
        };
        listed.borrow_mut().extend(items.iter().cloned());
        let next = order == PlayOrder::Next;
        // Each one put right after what plays: the last of them first, to keep their order.
        let mut in_turn: Vec<&MediaItem> = items.iter().collect();
        if next {
            in_turn.reverse();
        }
        player.update(cx, |player, cx| {
            for item in in_turn {
                let title = crate::browse::playing_title(item);
                let item = QueueItem::new(item.id.clone(), MediaKind::Video, title);
                let add = PlaybackCommand::Enqueue { item, next };
                player.request(Request::Command(add), CommandSource::RemoteSession, cx);
            }
        });
        true
    }

    /// A scripted run's verdict: prints what the window shows and how that is going. True if
    /// what plays moved, or if the grid has something in it, and nothing went wrong.
    fn check(&mut self, cx: &mut Context<Self>) -> bool {
        if let Some((header, text, _)) = &self.said {
            println!("check: said={header:?} {text:?}");
        }
        let passed = match &self.screen {
            Screen::Connecting => {
                println!("check: screen=connecting");
                false
            }
            Screen::Failed(problem) => {
                println!("check: screen=failed problem={problem:?}");
                false
            }
            Screen::SigningOut => {
                println!("check: screen=signing-out");
                false
            }
            Screen::SigningIn { form, .. } => {
                println!("check: screen=sign-in {}", form.read(cx).summary(cx));
                false
            }
            Screen::Browsing => self
                .browse
                .as_ref()
                .is_some_and(|(browse, _)| browse.read(cx).check()),
            Screen::Settings { view, .. } => {
                println!("check: screen=settings {}", view.read(cx).said(cx));
                true
            }
            Screen::Playing { player, .. } => player.update(cx, |player, cx| player.check(cx)),
        };
        // Nothing runs after this: what is on its way to the server is waited for here.
        if let Some(connection) = &self.connection {
            connection.finish();
        }
        passed
    }
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Everything under here at the size picked, as far as the window has room: the form
        // to sign in, and a board of keys to type with, need more of it.
        let tall = match &self.screen {
            Screen::SigningIn { .. } => true,
            Screen::Browsing => {
                let browse = self.browse.as_ref();
                browse.is_some_and(|(browse, _)| browse.read(cx).has_board())
            }
            _ => false,
        };
        size::fit(window, tall, cx);
        // A browser's history is as deep as the user is in here.
        platform::back::deep(self.depth(cx));
        // What is waited for: the mark, building itself, and under it what for.
        let line = |text: String, colour: u32| {
            div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(sized(20.))
                .bg(rgb(theme::GROUND))
                .text_color(rgb(colour))
                .child(parts::waiting(Mark::Blitfin, 56.))
                .child(text)
        };
        // Each screen paints its own background: under the player there must be none where
        // the picture shows through the window.
        let screen = match &self.screen {
            Screen::Connecting => {
                let line_of_text = match &self.address {
                    Some(address) => format!("Connecting to {address}"),
                    None => "Connecting to the server of last time".to_owned(),
                };
                line(line_of_text, theme::TEXT_QUIET).into_any_element()
            }
            // What was asked for on the way in could not be played. Whoever asked is
            // signed in all the same: one press, of anything, leads to what there is.
            Screen::Failed(problem) => div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap(sized(20.))
                .bg(rgb(theme::GROUND))
                .track_focus(&self.failed)
                .key_context(FAILED)
                .on_action(cx.listener(|this, _: &GoOn, window, cx| this.browse(window, cx)))
                .child(Icon::About.sized(36., theme::WRONG))
                .child(
                    div()
                        .max_w(sized(520.))
                        .text_center()
                        .text_size(sized(18.))
                        .child(sentence(problem)),
                )
                .child(
                    parts::button("go-on", Fill::White)
                        .debug_selector(|| "go-on".to_owned())
                        .child(Icon::Home.sized(18., theme::INK))
                        .child("Go to home")
                        .children(legend::press_on_fill(pad::Button::Accept, cx))
                        .on_click(cx.listener(|this, _, window, cx| this.browse(window, cx))),
                )
                .into_any_element(),
            Screen::SigningOut => {
                line("Signing out".to_owned(), theme::TEXT_QUIET).into_any_element()
            }
            Screen::SigningIn { form, .. } => form.clone().into_any_element(),
            Screen::Browsing => match &self.browse {
                Some((browse, _)) => browse.clone().into_any_element(),
                None => line(String::new(), theme::TEXT_QUIET).into_any_element(),
            },
            Screen::Settings { view, .. } => view.clone().into_any_element(),
            Screen::Playing { player, .. } => player.clone().into_any_element(),
        };
        let said = self.said.as_ref().map(|(header, text, _)| {
            let plate = parts::panel()
                .debug_selector(|| "said".to_owned())
                .max_w(sized(480.))
                .px(sized(18.))
                .py(sized(12.))
                .flex()
                .flex_col()
                .gap(sized(2.))
                .text_color(rgb(theme::TEXT))
                .children(
                    (!header.is_empty())
                        .then(|| div().font_weight(FontWeight::BOLD).child(header.clone())),
                )
                .children((!text.is_empty()).then(|| {
                    div()
                        .text_size(sized(13.))
                        .text_color(rgb(theme::TEXT_SOFT))
                        .child(text.clone())
                }));
            // Over the middle of the window's top, whatever is under it.
            div()
                .absolute()
                .top_12()
                .left_0()
                .right_0()
                .flex()
                .justify_center()
                .child(plate)
        });
        // Only from the grid: the entry in the menu bar is not to be picked elsewhere.
        let at_grid = matches!(self.screen, Screen::Browsing);
        div()
            .size_full()
            .relative()
            .font_family(theme::FONT)
            .when(at_grid, |root| {
                root.on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                    this.settings(window, cx);
                }))
            })
            .child(screen)
            .children(said)
    }
}

/// What a log would say, as a screen says it: begun with a capital and ended.
fn sentence(text: &str) -> String {
    let mut letters = text.chars();
    let Some(first) = letters.next() else {
        return String::new();
    };
    let end = if text.ends_with(['.', '?', '!']) {
        ""
    } else {
        "."
    };
    format!("{}{}{end}", first.to_uppercase(), letters.as_str())
}

/// What the server found, in the order it was asked for by `ids` and as many times, without
/// what it did not find.
fn in_order(found: &[MediaItem], ids: &[ItemId]) -> Vec<MediaItem> {
    let of = |id: &ItemId| found.iter().find(|item| &item.id == id).cloned();
    ids.iter().filter_map(of).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::browse::tests::item;
    use domain::ItemKind;

    #[test]
    fn what_another_client_sent_plays_in_the_order_it_was_sent() {
        let found = ["b", "c", "a"].map(|name| item(ItemKind::Movie, name));
        let ids = ["a", "gone", "b", "a"].map(ItemId::from);
        let names: Vec<String> = in_order(&found, &ids)
            .into_iter()
            .map(|item| item.name)
            .collect();
        assert_eq!(names, ["a", "b", "a"]);
        assert!(in_order(&found, &[]).is_empty());
    }

    #[test]
    fn a_screen_says_a_whole_sentence() {
        assert_eq!(
            sentence("nothing is called that"),
            "Nothing is called that."
        );
        assert_eq!(sentence("Is it there?"), "Is it there?");
        assert_eq!(sentence(""), "");
    }
}
