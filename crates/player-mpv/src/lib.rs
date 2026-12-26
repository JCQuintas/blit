//! libmpv behind the [`Player`] trait. No mpv type leaves this crate (plan D2).
//!
//! Loading, transport, tracks and events work everywhere. A picture needs a video output:
//! `MpvPlayer::create_video_view` on macOS, `MpvPlayer::create_wayland_video` on Wayland,
//! `attach_surface(VideoSurface::Xcb { .. })` on X11 and `VideoSurface::Win32 { .. }` on
//! Windows. Without one the player plays sound only.

// Native only. On wasm the crate is empty, so workspace-wide commands still work there.
#![cfg(not(target_arch = "wasm32"))]

mod ffi;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod wayland;

use domain::{
    AudioCapabilities, AudioCodec, AudioFormat, Container, MediaKind, PlayerCapabilities,
    SubtitleDelivery, SubtitleFormat, VideoCapabilities, VideoCodec, VideoFormat,
};
use ffi::{Core, Event, Value, Watch};
#[cfg(target_os = "macos")]
pub use macos::VideoView;
use player::{
    EndReason, Instant, LateFrames, LoadRequest, Player, PlayerError, PlayerEvent, PlayerSnapshot,
    Result, SeekTarget, SubMeta, SubtitleStart, Track, TrackId, TrackKind, TrackNotes, VideoParams,
    VideoSurface,
};
use std::{
    collections::VecDeque,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    thread::JoinHandle,
    time::Duration,
};
use url::Url;
#[cfg(target_os = "linux")]
pub use wayland::WaylandVideo;

/// While playing, the position is reported at most this often. [`Player::snapshot`] is not
/// affected: it always has the latest position mpv announced.
const POSITION_INTERVAL: Duration = Duration::from_millis(250);

// Ids of the observed properties.
const TIME_POS: u64 = 1;
const PAUSE: u64 = 2;
const PAUSED_FOR_CACHE: u64 = 3;
const SPEED: u64 = 4;
const TRACK_LIST: u64 = 5;
const AUDIO_OUT: u64 = 6;
const EOF_REACHED: u64 = 7;

/// What is handed on undecoded when that is asked for: all that mpv can wrap for a digital
/// link. Where the audio device refuses one of them, mpv decodes that as before.
// ponytail: one switch for all of them. A list to pick from when somebody's link (optical
// carries only the first and DTS without its extension) or television needs fewer.
const PASSED_THROUGH: &str = "ac3,eac3,dts-hd,truehd";

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    // Nothing guarded here is left half-updated by a panic.
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What the event thread and the player share.
struct Shared {
    snapshot: Mutex<PlayerSnapshot>,
    /// Events raised by calls on the player, for the event thread to deliver.
    pending: Mutex<Vec<PlayerEvent>>,
    adding: Mutex<Adding>,
    shutting_down: AtomicBool,
}

/// Subtitle files on their way into the file that is open. mpv fetches a file before it has
/// added it, so it is not waited on; and since it runs what it is not waited on side by side,
/// one file is sent at a time, for the tracks to come in the order they were asked for.
#[derive(Default)]
struct Adding {
    /// What `sub-add` takes for each: the address, how, the title and the language.
    waiting: VecDeque<[String; 4]>,
    in_flight: bool,
    /// The one in flight was for a file that has ended since: how it went is nobody's concern.
    forgotten: bool,
}

/// Has a problem delivered as an event, from whichever thread.
fn raise(core: &Core, shared: &Shared, problem: String) {
    lock(&shared.pending).push(PlayerEvent::Error(PlayerError(problem)));
    core.wakeup();
}

fn could_not_add(why: &str) -> String {
    format!("a subtitle file could not be added: {why}")
}

/// Sends the next subtitle file to mpv, unless one is in flight.
fn add_next_subtitles(core: &Core, shared: &Shared) {
    let mut adding = lock(&shared.adding);
    while !adding.in_flight
        && let Some([url, how, title, language]) = adding.waiting.pop_front()
    {
        match core.command_async(&["sub-add", &url, &how, &title, &language]) {
            Ok(()) => adding.in_flight = true,
            Err(why) => raise(core, shared, could_not_add(&why)),
        }
    }
}

pub struct MpvPlayer {
    core: Arc<Core>,
    shared: Arc<Shared>,
    events: Option<JoinHandle<()>>,
    /// `loadfile` gained an argument before its options in mpv 0.38 (client API 2.3).
    loadfile_takes_index: bool,
    /// How much of the bottom of the picture subtitles keep clear of, as fractions of its
    /// height: for what covers it, and because they were asked to stand higher.
    covered: f32,
    raised: f32,
    /// The drawing side of the video view, once there is one.
    #[cfg(target_os = "macos")]
    output: Option<macos::Output>,
    /// The drawing side of the Wayland surface, once there is one.
    #[cfg(target_os = "linux")]
    output: Option<wayland::Output>,
    /// mpv draws into a child of the window by itself: of an X11 window, or of one of
    /// Windows.
    #[cfg(any(target_os = "linux", target_os = "windows"))]
    in_child_window: bool,
}

impl MpvPlayer {
    /// A player with sound. `events` receives everything the player has to say.
    ///
    /// `events` runs on the player's own thread, one call at a time. It should hand the event
    /// over (to a channel, say) and return.
    pub fn new(events: impl FnMut(PlayerEvent) + Send + 'static) -> Result<Self> {
        Self::with_options(Box::new(events), &[])
    }

    /// A player with neither sound nor picture: for tests, and for finding out what a file is.
    pub fn without_output(events: impl FnMut(PlayerEvent) + Send + 'static) -> Result<Self> {
        Self::with_options(Box::new(events), &[("ao", "null")])
    }

    fn with_options(
        mut events: Box<dyn FnMut(PlayerEvent) + Send>,
        extra: &[(&str, &str)],
    ) -> Result<Self> {
        // On top of libmpv's embedding defaults (`mpv --show-profile=libmpv`): no config files,
        // no terminal, no key bindings, no on-screen controller, idle when there is no file.
        let mut options = vec![
            // No picture until a surface is attached.
            ("vo", "null"),
            // Open the appended item ahead of time, so the change to it has no gap.
            ("prefetch-playlist", "yes"),
            // Decode on the GPU where mpv knows that to be reliable.
            ("hwdec", "auto-safe"),
            // The last picture stays when the last file ends, as in the players people know
            // (docs/decisions/0067): mpv would go to nothing. Not paused for it: what is
            // played next plays.
            ("keep-open", "yes"),
            ("keep-open-pause", "no"),
        ];
        options.extend_from_slice(extra);
        // mpv's own helpers, written in Lua: its statistics, its console, its menus and the
        // rest. Each is a thread and an interpreter, started with every player, and reached
        // by keys that never get to mpv: the window has its own. They came with different
        // versions of mpv, and an mpv built without Lua has none of them.
        let helpers = [
            // Among them the one that hands an address to an external downloader. Never.
            ("ytdl", "no"),
            ("load-scripts", "no"),
            ("load-stats-overlay", "no"),
            ("load-console", "no"),
            ("load-auto-profiles", "no"),
            ("load-select", "no"),
            ("load-positioning", "no"),
            ("load-commands", "no"),
            ("load-context-menu", "no"),
        ];
        let core = Arc::new(Core::new(&options, &helpers).map_err(PlayerError)?);

        core.observe(TIME_POS, "time-pos", Watch::Double)
            .map_err(PlayerError)?;
        core.observe(PAUSE, "pause", Watch::Flag)
            .map_err(PlayerError)?;
        core.observe(PAUSED_FOR_CACHE, "paused-for-cache", Watch::Flag)
            .map_err(PlayerError)?;
        core.observe(SPEED, "speed", Watch::Double)
            .map_err(PlayerError)?;
        core.observe(TRACK_LIST, "track-list", Watch::Change)
            .map_err(PlayerError)?;
        core.observe(AUDIO_OUT, "audio-out-params/format", Watch::Change)
            .map_err(PlayerError)?;
        core.observe(EOF_REACHED, "eof-reached", Watch::Flag)
            .map_err(PlayerError)?;
        // mpv's passing remarks only when somebody listens at that level; they are many.
        core.request_log(log::log_enabled!(target: "mpv", log::Level::Info))
            .map_err(PlayerError)?;

        let shared = Arc::new(Shared {
            snapshot: Mutex::new(PlayerSnapshot {
                position: Duration::ZERO,
                at: Instant::now(),
                paused: false,
                rate: 1.0,
            }),
            pending: Mutex::new(Vec::new()),
            adding: Mutex::default(),
            shutting_down: AtomicBool::new(false),
        });
        let thread = std::thread::Builder::new()
            .name("mpv events".to_owned())
            .spawn({
                let (core, shared) = (core.clone(), shared.clone());
                move || EventLoop::new(&core, &shared).run(&mut *events)
            });
        let events = thread.map_err(|error| PlayerError(format!("mpv: event thread: {error}")))?;

        Ok(Self {
            core,
            shared,
            events: Some(events),
            loadfile_takes_index: ffi::client_api_version() >= (2, 3),
            covered: 0.,
            raised: 0.,
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            output: None,
            #[cfg(any(target_os = "linux", target_os = "windows"))]
            in_child_window: false,
        })
    }

    /// Wayland: creates the surface the picture is drawn into, below the window's own surface,
    /// and turns video output on. `width` and `height` are the window's size in buffer pixels,
    /// `scale` its integer scale. The window has to be transparent where the picture is to show.
    /// Afterwards `attach_surface(VideoSurface::Wayland { .. })` succeeds.
    ///
    /// # Safety
    /// `display` and `surface` must be the window's live `wl_display` and `wl_surface`, and
    /// stay so until both the returned value and this player are gone.
    #[cfg(target_os = "linux")]
    pub unsafe fn create_wayland_video(
        &mut self,
        display: std::ptr::NonNull<std::ffi::c_void>,
        surface: std::ptr::NonNull<std::ffi::c_void>,
        (width, height, scale): (i32, i32, i32),
    ) -> Result<WaylandVideo> {
        if self.output.is_some() {
            return Err(PlayerError(
                "mpv: the video surface exists already".to_owned(),
            ));
        }
        self.core.set("vo", "libmpv").map_err(PlayerError)?;
        // SAFETY: the caller vouches for `display` and `surface`.
        let created =
            unsafe { wayland::create(&self.core, display, surface, (width, height, scale)) };
        let (video, output) = created.map_err(|message| PlayerError(format!("mpv: {message}")))?;
        self.output = Some(output);
        Ok(video)
    }

    /// Creates the view the picture is drawn into and turns video output on. Call it once, on
    /// the main thread, and embed the view in a window; then
    /// `attach_surface(VideoSurface::AppKit)` succeeds.
    #[cfg(target_os = "macos")]
    pub fn create_video_view(&mut self) -> Result<VideoView> {
        if self.output.is_some() {
            return Err(PlayerError("mpv: the video view exists already".to_owned()));
        }
        self.core.set("vo", "libmpv").map_err(PlayerError)?;
        let (view, output) =
            macos::create(&self.core).map_err(|message| PlayerError(format!("mpv: {message}")))?;
        self.output = Some(output);
        Ok(view)
    }

    fn loadfile(&self, request: &LoadRequest, how: &str) -> Result<()> {
        let options = file_options(request)?;
        let mut args = vec!["loadfile", request.url.as_str(), how];
        if !options.is_empty() {
            if self.loadfile_takes_index {
                args.push("-1");
            }
            args.push(&options);
        }
        self.core.command(&args).map_err(PlayerError)
    }

    /// For calls that cannot return an error: the failure arrives as an event instead.
    fn report(&self, result: std::result::Result<(), String>) {
        if let Err(message) = result {
            raise(&self.core, &self.shared, message);
        }
    }

    fn set(&self, property: &str, value: &str) {
        self.report(self.core.set(property, value));
    }

    /// Puts subtitles as high as the more of the two things that keep them up asks.
    fn place_subtitles(&self) {
        // mpv places subtitles by a percentage of the picture's height, 100 being where they
        // are by themselves. Never above the middle, whatever is asked.
        let clear = self.covered.max(self.raised).clamp(0., 0.5);
        self.set("sub-pos", &format!("{:.1}", 100. - clear * 100.));
    }
}

/// What applies to one file only, as the option list `loadfile` takes. Every value is written
/// length-prefixed (`%n%...`), which is how mpv takes values containing commas or quotes.
fn file_options(request: &LoadRequest) -> Result<String> {
    let mut options: Vec<(&str, String)> = Vec::new();
    if request.kind == MediaKind::Audio {
        options.push(("vid", "no".to_owned()));
    }
    if !request.start.is_zero() {
        options.push(("start", format!("{:.3}", request.start.as_secs_f64())));
    }
    if let Some(TrackId(id)) = request.audio_track {
        options.push(("aid", id.to_string()));
    }
    match request.subtitle_track {
        SubtitleStart::PlayersChoice => {}
        SubtitleStart::Off => options.push(("sid", "no".to_owned())),
        SubtitleStart::Track(TrackId(id)) => options.push(("sid", id.to_string())),
    }
    if !request.headers.is_empty() {
        // All of them in one option: naming an option twice in this list keeps only the last.
        options.push(("http-header-fields", header_list(&request.headers)?));
    }
    let written: Vec<String> = options
        .iter()
        .map(|(name, value)| format!("{name}=%{}%{value}", value.len()))
        .collect();
    Ok(written.join(","))
}

/// Headers as the value of mpv's `http-header-fields`: a list whose items are separated by
/// commas, with a comma inside an item written `\,`. No other character is special
/// (`get_nextsep` in mpv's options/m_option.c), so a field ending in a backslash would swallow
/// the separator after it and cannot be written.
fn header_list(headers: &[(String, String)]) -> Result<String> {
    let mut fields = Vec::new();
    for (name, value) in headers {
        let field = format!("{name}: {value}");
        if field.ends_with('\\') || field.chars().any(char::is_control) {
            return Err(PlayerError(format!(
                "mpv: the {name} header cannot be sent as it is"
            )));
        }
        fields.push(field.replace(',', "\\,"));
    }
    Ok(fields.join(","))
}

fn yes_no(value: bool) -> &'static str {
    if value { "yes" } else { "no" }
}

impl Player for MpvPlayer {
    fn load(&mut self, request: LoadRequest) -> Result<()> {
        self.loadfile(&request, "replace")
    }

    fn append(&mut self, request: LoadRequest) -> Result<()> {
        self.clear_appended();
        // mpv opens an appended file ahead of time, before that file's own options apply, so
        // that first request goes without the file's headers. A server that insists on them
        // refuses it, and mpv then opens the file again when its turn comes, with the headers:
        // it plays, only not gaplessly. Seen with mpv 0.42; `tests/playback.rs` pins it down.
        self.loadfile(&request, "append")
    }

    fn clear_appended(&mut self) {
        // Clears the playlist except for the file that is playing.
        self.report(self.core.command(&["playlist-clear"]));
    }

    fn set_paused(&mut self, paused: bool) {
        self.set("pause", yes_no(paused));
    }

    fn seek(&mut self, target: SeekTarget) {
        let seconds = format!("{:.6}", target.0.as_secs_f64());
        self.report(self.core.command(&["seek", &seconds, "absolute+exact"]));
    }

    fn set_rate(&mut self, rate: f64) {
        self.set("speed", &rate.to_string());
    }

    fn set_volume(&mut self, volume: f32) {
        self.set("volume", &(volume.clamp(0.0, 1.0) * 100.0).to_string());
    }

    fn set_muted(&mut self, muted: bool) {
        self.set("mute", yes_no(muted));
    }

    fn can_pass_through(&self) -> bool {
        true
    }

    fn set_passthrough(&mut self, on: bool) {
        // Takes hold at once, in the middle of a file too: mpv opens its audio output anew.
        // That is mpv 0.41 and later; an older one goes by it from the next file on.
        self.set("audio-spdif", if on { PASSED_THROUGH } else { "" });
    }

    fn set_covered_bottom(&mut self, fraction: f32) {
        self.covered = fraction;
        self.place_subtitles();
    }

    fn set_subtitle_scale(&mut self, times: f32) {
        // Text, and what a file styles itself (`sub-ass-override` is `scale` unless
        // somebody's own settings say otherwise). Not pictures: mpv has nothing for those.
        self.set("sub-scale", &format!("{times:.2}"));
    }

    fn set_subtitle_look(&mut self, look: player::SubtitleLook) {
        use player::{SubtitleBack as Back, SubtitleEdge as Edge};
        // Text only, and not what a file styles itself: `sub-ass-override` is left as it
        // is, so somebody's typesetting stays theirs.
        let ([red, green, blue], alpha) = (look.colour.rgb(), look.opacity.alpha());
        // Alpha first, as mpv writes a colour.
        let colour = format!("#{alpha:02X}{red:02X}{green:02X}{blue:02X}");
        self.set("sub-color", &colour);
        self.set(
            "sub-bold",
            yes_no(look.weight == player::SubtitleWeight::Bold),
        );
        self.raised = look.position.raised();
        self.place_subtitles();
        let (outline, shadow) = match look.edge {
            Edge::Outline => ("2", "0"),
            Edge::Shadow => ("0", "2"),
            Edge::None => ("0", "0"),
        };
        self.set("sub-outline-size", outline);
        self.set("sub-shadow-offset", shadow);
        let [red, green, blue] = look.edge_colour.rgb();
        let edge = format!("{red:02X}{green:02X}{blue:02X}");
        self.set("sub-outline-color", &format!("#FF{edge}"));
        // The one colour is the shadow's without a box and the box's with one; alpha first.
        // So a shadow has the edge's colour only while there is no box.
        let (style, back) = match look.back {
            Back::None => ("outline-and-shadow", format!("#C0{edge}")),
            Back::Dim => ("background-box", "#80000000".to_owned()),
            Back::Black => ("background-box", "#FF000000".to_owned()),
        };
        self.set("sub-border-style", style);
        self.set("sub-back-color", &back);
    }

    fn select_track(&mut self, kind: TrackKind, id: Option<TrackId>) {
        let property = match kind {
            TrackKind::Video => "vid",
            TrackKind::Audio => "aid",
            TrackKind::Subtitle => "sid",
        };
        self.set(
            property,
            &id.map_or_else(|| "no".to_owned(), |TrackId(id)| id.to_string()),
        );
    }

    fn add_external_subtitle(&mut self, url: Url, meta: SubMeta) {
        // "auto": added without being switched to.
        let how = if meta.selected { "select" } else { "auto" };
        lock(&self.shared.adding).waiting.push_back([
            url.into(),
            how.to_owned(),
            meta.title.unwrap_or_default(),
            meta.language.unwrap_or_default(),
        ]);
        add_next_subtitles(&self.core, &self.shared);
    }

    fn attach_surface(&mut self, surface: VideoSurface) -> Result<()> {
        match surface {
            // The view is made by `create_video_view`, because that has to hand it to the UI.
            #[cfg(target_os = "macos")]
            VideoSurface::AppKit if self.output.is_some() => Ok(()),
            // Likewise made beforehand, by `create_wayland_video`.
            #[cfg(target_os = "linux")]
            VideoSurface::Wayland { .. } if self.output.is_some() => Ok(()),
            // mpv makes a child of that window and draws into it by itself. A child window
            // covers whatever its parent draws, so nothing of the UI shows over the picture
            // (docs/decisions/0006).
            #[cfg(target_os = "linux")]
            VideoSurface::Xcb { window } => {
                self.core
                    .set("wid", &window.to_string())
                    .map_err(PlayerError)?;
                self.core.set("vo", "gpu").map_err(PlayerError)?;
                self.in_child_window = true;
                Ok(())
            }
            // The same on Windows, of the window's `HWND`, with the output the plan names
            // for it (D3). Whether the UI can be had over that child is
            // docs/decisions/0005; until then it is as on X11 (docs/decisions/0060).
            #[cfg(target_os = "windows")]
            VideoSurface::Win32 { window } => {
                self.core
                    .set("wid", &window.to_string())
                    .map_err(PlayerError)?;
                self.core.set("vo", "gpu-next").map_err(PlayerError)?;
                self.in_child_window = true;
                Ok(())
            }
            _ => Err(PlayerError(format!(
                "mpv: no video output for {surface:?} here"
            ))),
        }
    }

    fn detach_surface(&mut self) {
        #[cfg(any(target_os = "macos", target_os = "linux"))]
        if let Some(mut output) = self.output.take() {
            output.shut_down();
            self.set("vo", "null");
        }
        #[cfg(any(target_os = "linux", target_os = "windows"))]
        if std::mem::take(&mut self.in_child_window) {
            self.set("vo", "null");
        }
    }

    fn stop(&mut self) {
        self.report(self.core.command(&["stop"]));
    }

    fn snapshot(&self) -> PlayerSnapshot {
        *lock(&self.shared.snapshot)
    }

    fn late_frames(&self) -> Option<LateFrames> {
        // As mpv's own statistics have them: left out by the decoder to catch up, left out
        // by the output for coming after their time, and, where mpv paces by the display,
        // shown late. Asked of mpv's core as this is called; it answers between two frames.
        let count = |name: &str| -> Option<u64> { self.core.get_string(name)?.parse().ok() };
        Some(LateFrames {
            dropped: count("frame-drop-count")? + count("decoder-frame-drop-count")?,
            delayed: count("vo-delayed-frame-count").unwrap_or(0),
        })
    }

    fn capabilities(&self) -> PlayerCapabilities {
        use SubtitleDelivery::{Embedded, External};
        use SubtitleFormat::{Ass, Pgs, Srt, Ssa, VobSub, Vtt};
        PlayerCapabilities {
            video: VideoCapabilities {
                // mpv plays what its ffmpeg reads, which is nearly everything: any file as it is.
                direct: vec![VideoFormat::default()],
                // Conversions come as HLS with MP4 segments. Every codec listed can be passed
                // through untouched; the first of each list is what a server encodes to when it
                // has to, so the cheap and universal ones lead.
                converted: Some(VideoFormat {
                    containers: vec![Container::Mp4],
                    video_codecs: vec![
                        VideoCodec::H264,
                        VideoCodec::Hevc,
                        VideoCodec::Av1,
                        VideoCodec::Vp9,
                    ],
                    audio_codecs: vec![
                        AudioCodec::Aac,
                        AudioCodec::Ac3,
                        AudioCodec::Eac3,
                        AudioCodec::Opus,
                        AudioCodec::Flac,
                        AudioCodec::Mp3,
                    ],
                }),
            },
            audio: AudioCapabilities {
                direct: vec![AudioFormat::default()],
                // ponytail: no converted audio yet. Say what to convert music to when music is
                // built; until then a music file over the bitrate limit is refused.
                converted: None,
            },
            subtitles: vec![
                (Srt, Embedded),
                (Vtt, Embedded),
                (Ass, Embedded),
                (Ssa, Embedded),
                (Pgs, Embedded),
                (VobSub, Embedded),
                (Srt, External),
                (Vtt, External),
                (Ass, External),
                (Ssa, External),
                // Beside a video it converts, a server hands these over as the file a disc
                // has them in, which is read as any other.
                (Pgs, External),
            ],
            picks_no_tracks: false,
        }
    }
}

impl Drop for MpvPlayer {
    fn drop(&mut self) {
        // The drawing has to stop before mpv does.
        self.detach_surface();
        self.shared.shutting_down.store(true, Ordering::Release);
        self.core.wakeup();
        if let Some(events) = self.events.take() {
            // The thread only ends by returning; if it panicked there is nothing left to do.
            let _ = events.join();
        }
        // `core` goes last, with its only other owner gone: that shuts mpv down.
    }
}

/// Turns what mpv announces into [`PlayerEvent`]s. Runs on its own thread.
struct EventLoop<'a> {
    core: &'a Core,
    shared: &'a Shared,
    /// Between a file's `Loaded` and its `EndOfFile`.
    loaded: bool,
    paused: bool,
    buffering: bool,
    seeking: bool,
    tracks: Vec<Track>,
    /// The sound leaves undecoded.
    passed_through: bool,
    position_reported: Option<Instant>,
}

impl<'a> EventLoop<'a> {
    fn new(core: &'a Core, shared: &'a Shared) -> Self {
        Self {
            core,
            shared,
            loaded: false,
            paused: false,
            buffering: false,
            seeking: false,
            tracks: Vec::new(),
            passed_through: false,
            position_reported: None,
        }
    }

    fn run(mut self, emit: &mut dyn FnMut(PlayerEvent)) {
        while !self.shared.shutting_down.load(Ordering::Acquire) {
            // Waits until mpv has something or `wakeup` is called.
            let event = self.core.wait_event(-1.0);
            for pending in std::mem::take(&mut *lock(&self.shared.pending)) {
                emit(pending);
            }
            if matches!(event, Event::Shutdown) {
                break;
            }
            self.handle(event, emit);
        }
    }

    fn handle(&mut self, event: Event, emit: &mut dyn FnMut(PlayerEvent)) {
        match event {
            Event::FileLoaded => {
                self.loaded = true;
                self.seeking = false;
                self.position_reported = None;
                self.tracks = self.read_tracks();
                let duration = self.core.get_f64("duration").and_then(seconds);
                emit(PlayerEvent::Loaded {
                    duration,
                    tracks: self.tracks.clone(),
                });
            }
            // The last file came to its end and mpv keeps its last picture, which it says
            // in this way and not as the end of a file: said on as that all the same. What
            // mpv says of the file when it does let go of it finds nothing loaded, and the
            // session takes an end while nothing plays for the end of what was replaced.
            Event::Property {
                id: EOF_REACHED,
                value: Value::Flag(true),
            } if self.loaded => {
                // Where it ended, which the last report at its interval fell short of.
                if let Some(pos) = self.core.get_f64("time-pos").and_then(seconds) {
                    self.position(pos, true, emit);
                }
                self.unloaded();
                emit(PlayerEvent::EndOfFile {
                    reason: EndReason::Eof,
                });
            }
            Event::EndFile(reason) => {
                self.unloaded();
                let reason = match reason {
                    ffi::EndReason::Eof => EndReason::Eof,
                    ffi::EndReason::Stopped => EndReason::Stopped,
                    ffi::EndReason::Error(message) => {
                        emit(PlayerEvent::Error(PlayerError(format!("mpv: {message}"))));
                        EndReason::Error
                    }
                    ffi::EndReason::Redirect => return,
                };
                emit(PlayerEvent::EndOfFile { reason });
            }
            Event::Seek => self.seeking = true,
            // Adding a subtitle file is all that is sent without waiting.
            Event::CommandDone(result) => {
                let forgotten = {
                    let mut adding = lock(&self.shared.adding);
                    adding.in_flight = false;
                    std::mem::take(&mut adding.forgotten)
                };
                if let Err(why) = result
                    && !forgotten
                {
                    emit(PlayerEvent::Error(PlayerError(could_not_add(&why))));
                }
                add_next_subtitles(self.core, self.shared);
            }
            Event::PlaybackRestart if self.seeking => {
                self.seeking = false;
                emit(PlayerEvent::Seeked);
                if let Some(pos) = self.core.get_f64("time-pos").and_then(seconds) {
                    self.position(pos, true, emit);
                }
            }
            Event::VideoReconfig => {
                let size = |name| {
                    self.core
                        .get_string(name)
                        .and_then(|value| value.parse().ok())
                };
                if let (Some(width), Some(height)) = (size("dwidth"), size("dheight")) {
                    emit(PlayerEvent::VideoParams(VideoParams { width, height }));
                }
            }
            Event::Property {
                id: TIME_POS,
                value: Value::Double(pos),
            } => {
                if let Some(pos) = seconds(pos) {
                    self.position(pos, false, emit);
                }
            }
            Event::Property {
                id: PAUSE,
                value: Value::Flag(paused),
            } if paused != self.paused => {
                self.paused = paused;
                lock(&self.shared.snapshot).paused = paused;
                emit(PlayerEvent::Paused(paused));
            }
            Event::Property {
                id: PAUSED_FOR_CACHE,
                value: Value::Flag(buffering),
            } if buffering != self.buffering => {
                self.buffering = buffering;
                emit(PlayerEvent::Buffering(buffering));
            }
            Event::Property {
                id: SPEED,
                value: Value::Double(rate),
            } => {
                lock(&self.shared.snapshot).rate = rate;
            }
            // The list also changes while a file is opening and closing; `Loaded` covers that.
            Event::Property { id: TRACK_LIST, .. } if self.loaded => {
                let tracks = self.read_tracks();
                if tracks != self.tracks {
                    self.tracks.clone_from(&tracks);
                    emit(PlayerEvent::TracksChanged(tracks));
                }
            }
            // What the audio output was opened with: mpv names undecoded formats "spdif-...".
            // Nothing is open between files, and then nothing is passed either.
            Event::Property { id: AUDIO_OUT, .. } => {
                let format = self.core.get_string("audio-out-params/format");
                let passed = format.is_some_and(|format| format.starts_with("spdif"));
                if passed != self.passed_through {
                    self.passed_through = passed;
                    emit(PlayerEvent::AudioPassedThrough(passed));
                }
            }
            Event::Log {
                level,
                origin,
                text,
            } => {
                let level = match level {
                    ffi::LogLevel::Error => log::Level::Error,
                    ffi::LogLevel::Warning => log::Level::Warn,
                    ffi::LogLevel::Remark => log::Level::Info,
                };
                let text = redact_addresses(text.trim_end());
                log::log!(target: "mpv", level, "{origin}: {text}");
            }
            _ => {}
        }
    }

    /// Nothing is loaded any more: what was still to be added was for that file.
    fn unloaded(&mut self) {
        self.loaded = false;
        let mut adding = lock(&self.shared.adding);
        adding.waiting.clear();
        adding.forgotten = adding.in_flight;
    }

    /// Keeps the snapshot exact and reports the position, at intervals unless `now`.
    fn position(&mut self, pos: Duration, now: bool, emit: &mut dyn FnMut(PlayerEvent)) {
        let at = Instant::now();
        {
            let mut snapshot = lock(&self.shared.snapshot);
            snapshot.position = pos;
            snapshot.at = at;
        }
        let due = self
            .position_reported
            .is_none_or(|last| at.duration_since(last) >= POSITION_INTERVAL);
        if now || due {
            self.position_reported = Some(at);
            emit(PlayerEvent::PositionChanged { pos, at });
        }
    }

    /// The whole list in one read, which mpv gives as JSON. Reading it field by field can mix
    /// two states while mpv is switching tracks.
    fn read_tracks(&self) -> Vec<Track> {
        let list: Option<serde_json::Value> = self
            .core
            .get_string("track-list")
            .and_then(|json| serde_json::from_str(&json).ok());
        let Some(serde_json::Value::Array(list)) = list else {
            return Vec::new();
        };
        list.iter()
            .filter_map(|track| {
                let text = |name: &str| track[name].as_str().map(str::to_owned);
                let flag = |name: &str| track[name].as_bool() == Some(true);
                // mpv calls a file of subtitles that has no title by the file's name, the
                // last part of an address included ("Stream.srt"): that is no title.
                let file = track["external-filename"].as_str();
                let file = file.and_then(|file| file.rsplit(['/', '\\']).next());
                let kind = match track["type"].as_str()? {
                    "video" => TrackKind::Video,
                    "audio" => TrackKind::Audio,
                    "sub" => TrackKind::Subtitle,
                    _ => return None,
                };
                Some(Track {
                    id: TrackId(track["id"].as_i64()?),
                    kind,
                    title: text("title").filter(|title| file != Some(title.as_str())),
                    language: text("lang"),
                    codec: text("codec"),
                    notes: TrackNotes {
                        forced: flag("forced"),
                        hearing_impaired: flag("hearing-impaired"),
                        external: flag("external"),
                        channels: track["demux-channel-count"]
                            .as_u64()
                            .and_then(|count| u8::try_from(count).ok()),
                    },
                    selected: flag("selected"),
                })
            })
            .collect()
    }
}

/// mpv's seconds as a duration. `None` for what cannot be one (negative, not a number).
fn seconds(value: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(value).ok()
}

/// `text` with the query of every address in it replaced. mpv names the address when a load
/// fails, and the address of a converted stream carries the access token in its query.
fn redact_addresses(text: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(scheme) = rest.find("://") {
        let end = rest[scheme..]
            .find(|character: char| {
                character.is_whitespace() || matches!(character, '"' | '\'' | '<' | '>')
            })
            .map_or(rest.len(), |length| scheme + length);
        let address = &rest[..end];
        match address[scheme..].find('?') {
            Some(query) => {
                redacted.push_str(&address[..scheme + query]);
                redacted.push_str("?<redacted>");
            }
            None => redacted.push_str(address),
        }
        rest = &rest[end..];
    }
    redacted.push_str(rest);
    redacted
}

#[cfg(test)]
mod tests {
    use super::redact_addresses;

    #[test]
    fn mpv_takes_how_big_subtitles_are_to_be() {
        use player::Player as _;
        let mut player = super::MpvPlayer::without_output(|_| {}).unwrap();
        let scale = |player: &super::MpvPlayer| {
            let said = player.core.get_string("sub-scale");
            said.and_then(|said| said.parse::<f64>().ok())
        };
        assert_eq!(scale(&player), Some(1.));
        player.set_subtitle_scale(1.5);
        assert_eq!(scale(&player), Some(1.5));
        player.set_subtitle_scale(1.);
        assert_eq!(scale(&player), Some(1.));
    }

    #[test]
    fn mpv_takes_how_subtitles_are_to_look() {
        use player::{
            Player as _, SubtitleBack, SubtitleColour, SubtitleEdge, SubtitleEdgeColour,
            SubtitleLook, SubtitleOpacity, SubtitlePosition, SubtitleWeight,
        };
        let mut player = super::MpvPlayer::without_output(|_| {}).unwrap();
        let said = |player: &super::MpvPlayer, name: &str| player.core.get_string(name);
        let size = |player: &super::MpvPlayer, name: &str| {
            said(player, name).and_then(|said| said.parse::<f64>().ok())
        };
        player.set_subtitle_look(SubtitleLook {
            colour: SubtitleColour::Yellow,
            edge: SubtitleEdge::Shadow,
            back: SubtitleBack::Dim,
            weight: SubtitleWeight::Bold,
            opacity: SubtitleOpacity::Half,
            position: SubtitlePosition::Raised,
            edge_colour: SubtitleEdgeColour::Blue,
        });
        assert_eq!(
            said(&player, "sub-outline-color").as_deref(),
            Some("#FF1E46C8")
        );
        // Without a box the shadow is the edge's colour too.
        player.set_subtitle_look(SubtitleLook {
            edge: SubtitleEdge::Shadow,
            edge_colour: SubtitleEdgeColour::Red,
            ..SubtitleLook::default()
        });
        assert_eq!(
            said(&player, "sub-back-color").as_deref(),
            Some("#C0C81E1E")
        );
        player.set_subtitle_look(SubtitleLook {
            colour: SubtitleColour::Yellow,
            edge: SubtitleEdge::Shadow,
            back: SubtitleBack::Dim,
            weight: SubtitleWeight::Bold,
            opacity: SubtitleOpacity::Half,
            position: SubtitlePosition::Raised,
            edge_colour: SubtitleEdgeColour::Blue,
        });
        // mpv says a colour back as it was told it, alpha first: half of the letters.
        assert_eq!(said(&player, "sub-color").as_deref(), Some("#80FFE64D"));
        assert_eq!(said(&player, "sub-bold").as_deref(), Some("yes"));
        // A tenth up; what covers more of the bottom than that holds instead, and what
        // covers less does not bring them down.
        assert_eq!(size(&player, "sub-pos"), Some(90.));
        player.set_covered_bottom(0.25);
        assert_eq!(size(&player, "sub-pos"), Some(75.));
        player.set_covered_bottom(0.);
        assert_eq!(size(&player, "sub-pos"), Some(90.));
        assert_eq!(size(&player, "sub-outline-size"), Some(0.));
        assert_eq!(size(&player, "sub-shadow-offset"), Some(2.));
        assert_eq!(
            said(&player, "sub-border-style").as_deref(),
            Some("background-box")
        );
        assert_eq!(
            said(&player, "sub-back-color").as_deref(),
            Some("#80000000")
        );
        player.set_subtitle_look(SubtitleLook::default());
        assert_eq!(said(&player, "sub-color").as_deref(), Some("#FFFFFFFF"));
        assert_eq!(said(&player, "sub-bold").as_deref(), Some("no"));
        assert_eq!(size(&player, "sub-pos"), Some(100.));
        assert_eq!(
            said(&player, "sub-outline-color").as_deref(),
            Some("#FF000000")
        );
        assert_eq!(size(&player, "sub-outline-size"), Some(2.));
        assert_eq!(
            said(&player, "sub-border-style").as_deref(),
            Some("outline-and-shadow")
        );
    }

    #[test]
    fn the_query_of_an_address_never_reaches_the_log() {
        assert_eq!(
            redact_addresses(
                "Failed to open http://host:8096/videos/1/master.m3u8?DeviceId=d&ApiKey=secret&x=1."
            ),
            "Failed to open http://host:8096/videos/1/master.m3u8?<redacted>"
        );
        assert_eq!(
            redact_addresses("a https://one/x?k=secret1 b \"http://two/y?k=secret2\" c"),
            "a https://one/x?<redacted> b \"http://two/y?<redacted>\" c"
        );
    }

    #[test]
    fn everything_else_is_left_alone() {
        for text in [
            "",
            "plain words, and a question?",
            "Failed to open file:///home/someone/a%20b.mkv.",
            "http://host/path/without/query",
            "ends with ://",
        ] {
            assert_eq!(redact_addresses(text), text);
        }
    }
}
