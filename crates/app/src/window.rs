use crate::{
    args::{Args, What},
    paths,
    server::{self, Network},
};
use domain::{ItemId, MediaKind, PlayerCapabilities, QueueId, QueueItem};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, MouseButton, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, rgb, size,
};
use jellyfin::{Jellyfin, NowPlaying, PlayMethod};
use platform::storage::FileValues;
use player::{
    CommandSource, Instant, LoadRequest, LocalAuthority, PlaybackCommand, PlaybackSession,
    Player as _, PlayerEvent, SessionEvent, Status,
    reporting::{Report, ReportKind, ReportSchedule},
};
use player_mpv::MpvPlayer;
use std::{collections::HashMap, path::Path, sync::Arc, time::Duration};
use url::Url;

/// Where what is played comes from.
enum Origin {
    /// A file or an address, as it is.
    Direct(Url),
    /// A Jellyfin server, which is asked how to play each item. `client` is there once signed in.
    Server {
        network: Network,
        client: Option<Arc<Jellyfin>>,
        max_bitrate: Option<u32>,
    },
}

struct PlayerWindow {
    /// `None` when starting failed (`problem` says why) and once playback is shut down.
    session: Option<PlaybackSession>,
    origin: Option<Origin>,
    /// What the player says it can take; the server is told this.
    capabilities: PlayerCapabilities,
    title: String,
    /// How the server delivers what is playing, once it has said.
    method: Option<PlayMethod>,
    /// The id this installation goes by on servers, once read or made up.
    device_id: Option<String>,
    /// When the server is due to hear about playback.
    reports: ReportSchedule,
    /// What to tell it for each item it was asked about.
    negotiated: HashMap<QueueId, NowPlaying>,
    /// Where the server says the user left off in each item, to start from there.
    left_off: HashMap<ItemId, Duration>,
    problem: Option<String>,
    /// The view mpv draws into, and GPUI's handle for it. Declared after `session` so the
    /// player, which stops the drawing, goes first.
    #[cfg(target_os = "macos")]
    video: Option<(player_mpv::VideoView, gpui::NativeView)>,
}

impl PlayerWindow {
    fn new(args: Args, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            session: None,
            origin: None,
            capabilities: PlayerCapabilities::default(),
            title: String::new(),
            method: None,
            device_id: None,
            reports: ReportSchedule::new(),
            negotiated: HashMap::new(),
            left_off: HashMap::new(),
            problem: None,
            #[cfg(target_os = "macos")]
            video: None,
        };
        // A scripted run makes no sound.
        if let Err(problem) = this.start(args.what, args.check.is_some(), window, cx) {
            this.problem = Some(problem);
        }
        if let Some(after) = args.check {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(after).await;
                let passed = this.update(cx, |this, _| this.check(args.shot.as_deref()));
                // Playback is shut down in `check`; nothing is left to tear down.
                std::process::exit(if passed.unwrap_or(false) { 0 } else { 1 });
            })
            .detach();
        }
        this
    }

    fn start(
        &mut self,
        what: What,
        silent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        // The player speaks on its own thread; this carries what it says to the UI thread.
        let (sender, mut events) = mpsc::unbounded();
        #[cfg_attr(
            not(target_os = "macos"),
            expect(unused_mut, reason = "video output is macOS only so far")
        )]
        let mut player = MpvPlayer::new(move |event| {
            let _ = sender.unbounded_send(event);
        })
        .map_err(|error| error.to_string())?;
        self.capabilities = player.capabilities();

        #[cfg(target_os = "macos")]
        {
            let view = player
                .create_video_view()
                .map_err(|error| error.to_string())?;
            // SAFETY: a live `NSView` that is in no view hierarchy yet, as GPUI asks; windows
            // and their views are made on the main thread.
            let native = unsafe { gpui::NativeView::new(view.ns_view(), window, cx) }
                .map_err(|error| error.to_string())?;
            native.set_background(gpui::black(), cx);
            player
                .attach_surface(player::VideoSurface::AppKit)
                .map_err(|error| error.to_string())?;
            self.video = Some((view, native));
        }
        #[cfg(not(target_os = "macos"))]
        let _ = window;

        let mut session = PlaybackSession::new(Box::new(player), Box::new(LocalAuthority));
        if silent {
            session.dispatch(
                PlaybackCommand::SetMuted(true),
                CommandSource::LocalUi,
                Instant::now(),
            );
        }
        self.session = Some(session);
        cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |this, cx| this.on_player_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();

        match what {
            What::Direct(url) => {
                // A file by its name as the file system has it; an address by its last part.
                let file = url.to_file_path().ok();
                let file_name = file.as_deref().and_then(|path| path.file_name());
                self.title = match file_name {
                    Some(name) => name.to_string_lossy().into_owned(),
                    None => url
                        .path_segments()
                        .and_then(|mut parts| parts.next_back())
                        .unwrap_or_default()
                        .to_owned(),
                };
                self.origin = Some(Origin::Direct(url));
                self.play(
                    QueueItem::new("command-line", MediaKind::Video, self.title.clone()),
                    cx,
                );
            }
            What::Server(args) => {
                let network = Network::new()?;
                let max_bitrate = args.max_bitrate;
                self.title = format!("connecting to {}", args.address);
                self.origin = Some(Origin::Server {
                    network,
                    client: None,
                    max_bitrate,
                });
                cx.spawn(async move |this, cx| {
                    // Read from the settings directory here, on the UI's executor: the store
                    // does its file work on other threads, and its futures cannot leave this one.
                    let device_id = match paths::config_dir() {
                        Ok(dir) => server::device_id(&FileValues::new(dir)).await,
                        Err(problem) => Err(problem),
                    };
                    let connecting = this.update(cx, |this, _| {
                        let device_id = device_id?;
                        this.device_id = Some(device_id.clone());
                        match &this.origin {
                            Some(Origin::Server { network, .. }) => {
                                Ok(network.run(server::connect(args, device_id)))
                            }
                            _ => Err("the server connection went away".to_owned()),
                        }
                    });
                    let connected = match connecting {
                        Ok(Ok(connecting)) => connecting.await,
                        Ok(Err(problem)) => Err(problem),
                        // The window is gone.
                        Err(_) => return,
                    };
                    this.update(cx, |this, cx| match connected {
                        Ok((signed_in, item)) => {
                            if let Some(Origin::Server { client, .. }) = &mut this.origin {
                                *client = Some(signed_in);
                            }
                            this.title.clone_from(&item.name);
                            this.left_off
                                .insert(item.id.clone(), item.user_data.resume_position);
                            this.play(QueueItem::new(item.id, MediaKind::Video, item.name), cx);
                        }
                        Err(problem) => {
                            this.problem = Some(problem);
                            cx.notify();
                        }
                    })
                    .ok();
                })
                .detach();
            }
        }
        Ok(())
    }

    fn play(&mut self, item: QueueItem, cx: &mut Context<Self>) {
        self.press(
            PlaybackCommand::SetQueue {
                items: vec![item],
                start: 0,
            },
            cx,
        );
    }

    fn on_player_event(&mut self, event: PlayerEvent, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.handle_player_event(event, Instant::now());
        }
        self.settle(cx);
    }

    fn press(&mut self, command: PlaybackCommand, cx: &mut Context<Self>) {
        if let Some(session) = &mut self.session {
            session.dispatch(command, CommandSource::LocalUi, Instant::now());
        }
        self.settle(cx);
    }

    /// Answers what the session asks for until it asks for nothing more.
    fn settle(&mut self, cx: &mut Context<Self>) {
        loop {
            let Some(session) = &mut self.session else {
                return;
            };
            let events = session.take_events();
            if events.is_empty() {
                break;
            }
            for event in events {
                match event {
                    SessionEvent::SourceNeeded {
                        queue_id, item_id, ..
                    } => self.find_source(queue_id, item_id, cx),
                    SessionEvent::PlayerError(error) => self.problem = Some(error.to_string()),
                    SessionEvent::CommandRejected { .. }
                    | SessionEvent::StateChanged
                    | SessionEvent::PositionChanged
                    | SessionEvent::QueueChanged => {}
                }
            }
        }
        let due = match &self.session {
            Some(session) => self.reports.update(session.state(), Instant::now()),
            None => Vec::new(),
        };
        for report in due {
            self.send_report(report);
        }
        cx.notify();
    }

    /// Tells the server, if there is one, what the schedule says is due.
    fn send_report(&mut self, report: Report) {
        let Some(Origin::Server {
            network,
            client: Some(client),
            ..
        }) = &self.origin
        else {
            return;
        };
        let Some(negotiated) = self.negotiated.get(&report.item) else {
            return;
        };
        let playing = NowPlaying {
            position: report.position,
            paused: report.paused,
            ..negotiated.clone()
        };
        if report.kind == ReportKind::Stopped {
            self.negotiated.remove(&report.item);
        }
        network.send(server::report(client.clone(), report.kind, playing));
    }

    /// Ends playback. The server is told where it stopped, and that is waited for briefly;
    /// then the player goes, which stops the drawing before mpv shuts down.
    fn shut_down(&mut self) {
        if let Some(report) = self.reports.finish() {
            self.send_report(report);
        }
        if let Some(Origin::Server { network, .. }) = &self.origin {
            network.finish(Duration::from_secs(3));
        }
        self.session = None;
    }

    /// Gets the session what it needs to play an item: at once for a plain address, after
    /// asking the server otherwise.
    fn find_source(&mut self, queue_id: QueueId, item: ItemId, cx: &mut Context<Self>) {
        match &self.origin {
            Some(Origin::Direct(url)) => {
                let request = LoadRequest::new(url.clone(), MediaKind::Video);
                if let Some(session) = &mut self.session {
                    session.provide_source(queue_id, request);
                }
            }
            Some(Origin::Server {
                network,
                client: Some(client),
                max_bitrate,
            }) => {
                let start = self.left_off.get(&item).copied().unwrap_or_default();
                let negotiating = network.run(server::negotiate(
                    client.clone(),
                    item,
                    self.capabilities.clone(),
                    *max_bitrate,
                    start,
                ));
                cx.spawn(async move |this, cx| {
                    let negotiated = negotiating.await;
                    this.update(cx, |this, cx| {
                        match negotiated {
                            Ok((request, playing)) => {
                                this.method = Some(playing.method);
                                this.negotiated.insert(queue_id, playing);
                                if let Some(session) = &mut this.session {
                                    session.provide_source(queue_id, request);
                                }
                            }
                            Err(problem) => this.problem = Some(problem),
                        }
                        this.settle(cx);
                    })
                    .ok();
                })
                .detach();
            }
            // Nothing is queued before the server is connected.
            Some(Origin::Server { client: None, .. }) | None => {}
        }
    }

    fn status_line(&self) -> String {
        if let Some(problem) = &self.problem {
            return problem.clone();
        }
        let Some(session) = &self.session else {
            return "stopped".to_owned();
        };
        let state = session.state();
        let what = match state.status {
            Status::Idle => "idle",
            Status::Loading => "loading",
            Status::Loaded if state.buffering => "buffering",
            Status::Loaded if state.paused => "paused",
            Status::Loaded => "playing",
        };
        let how = match self.method {
            Some(PlayMethod::DirectPlay) => "  ·  as it is",
            Some(PlayMethod::Transcode) => "  ·  converted by the server",
            None => "",
        };
        let clock = |time: Duration| format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60);
        let time = match state.duration {
            Some(duration) => format!("{} / {}", clock(state.position), clock(duration)),
            None => clock(state.position),
        };
        format!("{}  ·  {what}  {time}{how}", self.title)
    }

    /// The scripted run's verdict: prints what happened, takes the picture, shuts playback down.
    fn check(&mut self, shot: Option<&Path>) -> bool {
        let (status, position) = match &self.session {
            Some(session) => (
                format!("{:?}", session.state().status),
                session.state().position,
            ),
            None => ("no session".to_owned(), Duration::ZERO),
        };
        #[cfg(target_os = "macos")]
        let frames = self
            .video
            .as_ref()
            .map_or(0, |(view, _)| view.frames_drawn());
        #[cfg(not(target_os = "macos"))]
        let frames = 0u64;
        println!(
            "check: status={status} position={:.2}s frames={frames} method={:?} title={:?} device={:?} problem={:?}",
            position.as_secs_f64(),
            self.method,
            self.title,
            self.device_id,
            self.problem
        );
        if let Some(shot) = shot {
            match self.screenshot(shot) {
                Ok(()) => println!("check: window saved to {}", shot.display()),
                Err(problem) => println!("check: no picture of the window: {problem}"),
            }
        }
        self.shut_down();
        self.problem.is_none() && frames > 0 && position > Duration::from_secs(1)
    }

    /// Only this window, also when another one covers it.
    #[cfg(target_os = "macos")]
    fn screenshot(&self, to: &Path) -> Result<(), String> {
        use objc2::{msg_send, runtime::AnyObject};
        let (view, _) = self.video.as_ref().ok_or("no video view")?;
        // SAFETY: `ns_view` is a live `NSView`; `window` returns its `NSWindow` or nil, and
        // `windowNumber` an integer.
        let number: isize = unsafe {
            let view: *mut AnyObject = view.ns_view().as_ptr().cast();
            let ns_window: *mut AnyObject = msg_send![view, window];
            if ns_window.is_null() {
                return Err("the view is in no window".to_owned());
            }
            msg_send![ns_window, windowNumber]
        };
        let status = std::process::Command::new("screencapture")
            .args(["-x", "-o", "-l", &number.to_string()])
            .arg(to)
            .status()
            .map_err(|error| format!("screencapture: {error}"))?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("screencapture: {status}"))
        }
    }

    #[cfg(not(target_os = "macos"))]
    fn screenshot(&self, _: &Path) -> Result<(), String> {
        Err("not built for this platform yet".to_owned())
    }
}

/// Closing the window ends playback the same way.
impl Drop for PlayerWindow {
    fn drop(&mut self) {
        self.shut_down();
    }
}

impl Render for PlayerWindow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(target_os = "macos")]
        let video = self.video.as_ref().map(|(view, native)| {
            view.set_backing_scale(f64::from(window.scale_factor()));
            div().absolute().inset_0().child(native.clone())
        });
        #[cfg(not(target_os = "macos"))]
        let video = {
            let _ = window;
            None::<gpui::Div>
        };
        div()
            .size_full()
            .relative()
            .bg(gpui::black())
            .children(video)
            // Drawn after the video and above it: the controls are GPUI's.
            .child(
                div()
                    .absolute()
                    .left_3()
                    .bottom_3()
                    .px_2()
                    .py_1()
                    .rounded_md()
                    .bg(rgb(0x111827))
                    .text_color(rgb(0xf9fafb))
                    .text_sm()
                    .child(self.status_line()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.press(PlaybackCommand::TogglePause, cx)),
            )
    }
}

pub fn run(args: Args) {
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds {
            origin: point(px(80.), px(80.)),
            size: size(px(960.), px(540.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some("Blitfin".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        // Closing the window ends the program.
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        if let Err(error) = cx.open_window(options, |window, cx| {
            cx.new(|cx| PlayerWindow::new(args, window, cx))
        }) {
            eprintln!("could not open a window: {error}");
            cx.quit();
        }
        cx.activate(true);
    });
}
