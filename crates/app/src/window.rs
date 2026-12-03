use crate::source::{Located, Opened, Source};
use domain::{ItemId, PlayerCapabilities, QueueId};
use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    App, Bounds, Context, MouseButton, TitlebarOptions, Window, WindowBounds, WindowOptions, div,
    point, prelude::*, px, rgb, size,
};
use player::{
    CommandSource, Instant, LocalAuthority, PlaybackCommand, PlaybackSession, Player as _,
    PlayerEvent, SessionEvent, Status,
    reporting::{Report, ReportKind, ReportSchedule},
};
use player_mpv::MpvPlayer;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

/// A scripted run: play for a while without sound, print what happened, and exit with 0 only
/// if frames were drawn and the position moved.
#[derive(Debug, PartialEq)]
pub struct Check {
    pub after: Duration,
    /// Where to save a picture of the window just before the end.
    pub shot: Option<PathBuf>,
}

impl Check {
    /// Takes `--check <seconds>` and `--shot <png>` out of a program's arguments, so each
    /// program only parses its own.
    pub fn take(args: &mut Vec<String>) -> Result<Option<Self>, String> {
        let mut value_of = |option: &str, what: &str| -> Result<Option<String>, String> {
            let Some(at) = args.iter().position(|arg| arg == option) else {
                return Ok(None);
            };
            if at + 1 >= args.len() {
                return Err(format!("{option} needs {what}"));
            }
            args.remove(at);
            Ok(Some(args.remove(at)))
        };
        let seconds = value_of("--check", "a number of seconds")?;
        let shot = value_of("--shot", "a file name")?.map(PathBuf::from);
        let Some(seconds) = seconds else {
            return if shot.is_some() {
                Err("--shot needs --check".to_owned())
            } else {
                Ok(None)
            };
        };
        let seconds = seconds
            .parse::<f64>()
            .ok()
            .filter(|seconds| seconds.is_finite() && *seconds > 0.);
        let after = Duration::from_secs_f64(seconds.ok_or("--check needs a number of seconds")?);
        Ok(Some(Self { after, shot }))
    }
}

struct PlayerWindow {
    /// `None` when starting failed (`problem` says why) and once playback is shut down.
    session: Option<PlaybackSession>,
    /// Where what is played comes from.
    source: Box<dyn Source>,
    /// What the player says it can take; the source is told this.
    capabilities: PlayerCapabilities,
    title: String,
    /// What the source said about how the current item is delivered.
    note: Option<String>,
    /// When the source is due to hear about playback.
    reports: ReportSchedule,
    /// Which item each queue entry the session asked about is, for the reports.
    items: HashMap<QueueId, ItemId>,
    problem: Option<String>,
    /// The view mpv draws into, and GPUI's handle for it. Declared after `session` so the
    /// player, which stops the drawing, goes first.
    #[cfg(target_os = "macos")]
    video: Option<(player_mpv::VideoView, gpui::NativeView)>,
}

impl PlayerWindow {
    fn new(
        source: Box<dyn Source>,
        check: Option<Check>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut this = Self {
            session: None,
            title: source.waiting(),
            source,
            capabilities: PlayerCapabilities::default(),
            note: None,
            reports: ReportSchedule::new(),
            items: HashMap::new(),
            problem: None,
            #[cfg(target_os = "macos")]
            video: None,
        };
        // A scripted run makes no sound.
        match this.start_player(check.is_some(), window, cx) {
            Ok(()) => this.open(cx),
            Err(problem) => this.problem = Some(problem),
        }
        if let Some(check) = check {
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor().timer(check.after).await;
                let passed = this.update(cx, |this, _| this.check(check.shot.as_deref()));
                // Playback is shut down in `check`; nothing is left to tear down.
                std::process::exit(if passed.unwrap_or(false) { 0 } else { 1 });
            })
            .detach();
        }
        this
    }

    fn start_player(
        &mut self,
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
        let forward = move |event| {
            let _ = sender.unbounded_send(event);
        };
        // A scripted run opens no audio device at all: no sound, and none needed.
        let mut player = if silent {
            MpvPlayer::without_output(forward)
        } else {
            MpvPlayer::new(forward)
        }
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

        self.session = Some(PlaybackSession::new(
            Box::new(player),
            Box::new(LocalAuthority),
        ));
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
        Ok(())
    }

    /// Asks the source what to play first, and plays it.
    fn open(&mut self, cx: &mut Context<Self>) {
        let opening = self.source.open();
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            this.update(cx, |this, cx| match opened {
                Ok(Opened { item, title }) => {
                    this.title = title;
                    this.press(
                        PlaybackCommand::SetQueue {
                            items: vec![item],
                            start: 0,
                        },
                        cx,
                    );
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

    /// Answers what the session asks for until it asks for nothing more, then tells the source
    /// what is due to be told.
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
                    } => self.locate(queue_id, item_id, cx),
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
            self.report(report);
        }
        cx.notify();
    }

    /// Gets the session what it needs to play an item, from the source.
    fn locate(&mut self, queue_id: QueueId, item: ItemId, cx: &mut Context<Self>) {
        let locating = self.source.locate(&item, &self.capabilities);
        self.items.insert(queue_id, item);
        cx.spawn(async move |this, cx| {
            let located = locating.await;
            this.update(cx, |this, cx| {
                match located {
                    Ok(Located { request, note }) => {
                        this.note = note;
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

    fn report(&mut self, report: Report) {
        let item = if report.kind == ReportKind::Stopped {
            self.items.remove(&report.item)
        } else {
            self.items.get(&report.item).cloned()
        };
        if let Some(item) = item {
            self.source.report(&item, report);
        }
    }

    /// Ends playback. The source is told where it stopped and given a moment to pass that on;
    /// then the player goes, which stops the drawing before mpv shuts down.
    fn shut_down(&mut self) {
        if let Some(report) = self.reports.finish() {
            self.report(report);
        }
        self.source.finish();
        self.session = None;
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
        let clock = |time: Duration| format!("{}:{:02}", time.as_secs() / 60, time.as_secs() % 60);
        let time = match state.duration {
            Some(duration) => format!("{} / {}", clock(state.position), clock(duration)),
            None => clock(state.position),
        };
        match &self.note {
            Some(note) => format!("{}  ·  {what}  {time}  ·  {note}", self.title),
            None => format!("{}  ·  {what}  {time}", self.title),
        }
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
        let from_the_source = match self.source.summary() {
            summary if summary.is_empty() => summary,
            summary => format!(" {summary}"),
        };
        println!(
            "check: status={status} position={:.2}s frames={frames} title={:?}{from_the_source} problem={:?}",
            position.as_secs_f64(),
            self.title,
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

/// Opens the program's window and plays what `source` gives. `name` is the window's title.
/// Returns when the program is to end, if the platform lets it return at all.
pub fn run(name: &'static str, source: Box<dyn Source>, check: Option<Check>) {
    gpui_platform::application().run(move |cx: &mut App| {
        let bounds = Bounds {
            origin: point(px(80.), px(80.)),
            size: size(px(960.), px(540.)),
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(name.into()),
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
        let opened = cx.open_window(options, |window, cx| {
            cx.new(|cx| PlayerWindow::new(source, check, window, cx))
        });
        if let Err(error) = opened {
            log::error!("could not open a window: {error}");
            cx.quit();
        }
        cx.activate(true);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn take(args: &[&str]) -> (Result<Option<Check>, String>, Vec<String>) {
        let mut args: Vec<String> = args.iter().map(|arg| (*arg).to_owned()).collect();
        (Check::take(&mut args), args)
    }

    #[test]
    fn the_check_options_are_taken_out_and_the_rest_is_left() {
        let (check, rest) = take(&["a.mkv", "--check", "2.5", "--other", "--shot", "out.png"]);
        assert_eq!(
            check,
            Ok(Some(Check {
                after: Duration::from_millis(2500),
                shot: Some("out.png".into())
            }))
        );
        assert_eq!(rest, ["a.mkv", "--other"]);

        let (check, rest) = take(&["a.mkv"]);
        assert_eq!(check, Ok(None));
        assert_eq!(rest, ["a.mkv"]);
    }

    #[test]
    fn nonsense_is_refused() {
        for args in [
            &["--check"][..],
            &["--check", "soon"],
            &["--check", "0"],
            &["--check", "2", "--shot"],
            &["--shot", "x.png"],
        ] {
            assert!(take(args).0.is_err(), "{args:?}");
        }
    }
}
