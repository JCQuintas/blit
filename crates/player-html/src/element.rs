//! The player itself: a `<video>` element, which the page shows under the window's canvas.

use crate::formats;
use domain::PlayerCapabilities;
use js_sys::{Function, Reflect};
use player::{
    EndReason, LateFrames, LoadRequest, Player, PlayerError, PlayerEvent, PlayerSnapshot, Result,
    SeekTarget, SubMeta, Track, TrackId, TrackKind, VideoParams, VideoSurface,
};
use std::{
    cell::{Cell, RefCell},
    rc::{Rc, Weak},
    time::Duration,
};
use url::Url;
use wasm_bindgen::{JsCast, JsValue, closure::Closure, prelude::wasm_bindgen};
use web_sys::{
    AutoKeyword, Document, EventTarget, HtmlTrackElement, HtmlVideoElement, TextTrackMode, VttCue,
};
use web_time::Instant;

// The player is handed about as `Send`, which a page's element is not. With one thread there
// is nowhere to send it; with more, this would have to be thought through again.
#[cfg(target_feature = "atomics")]
compile_error!("player-html is written for a build without threads");

#[wasm_bindgen]
extern "C" {
    /// hls.js, where the page has loaded it before this module: it reads HLS playlists in
    /// browsers that do not.
    type Hls;
    #[wasm_bindgen(constructor, catch)]
    fn new(config: &JsValue) -> std::result::Result<Hls, JsValue>;
    #[wasm_bindgen(static_method_of = Hls, js_name = isSupported, catch)]
    fn is_supported() -> std::result::Result<bool, JsValue>;
    #[wasm_bindgen(method, js_name = loadSource)]
    fn load_source(this: &Hls, url: &str);
    #[wasm_bindgen(method, js_name = attachMedia)]
    fn attach_media(this: &Hls, media: &HtmlVideoElement);
    #[wasm_bindgen(method)]
    fn on(this: &Hls, event: &str, heard: &Function);
    #[wasm_bindgen(method)]
    fn destroy(this: &Hls);
}

/// What the element is listened to for.
const HEARD: [&str; 11] = [
    "loadedmetadata",
    "resize",
    "timeupdate",
    "play",
    "pause",
    "waiting",
    "playing",
    "canplay",
    "seeked",
    "ended",
    "error",
];

fn document() -> Result<Document> {
    web_sys::window()
        .and_then(|window| window.document())
        .ok_or_else(|| PlayerError("there is no page to play in".to_owned()))
}

/// A time the element gave, where it is one: it says "not a number" for a length it does not
/// know, and "infinite" for a stream without an end.
fn time(seconds: f64) -> Option<Duration> {
    Duration::try_from_secs_f64(seconds).ok()
}

/// What a browser's own subtitles are told for a look, as the inside of a rule.
fn cue(look: player::SubtitleLook) -> String {
    use player::{SubtitleBack as Back, SubtitleEdge as Edge};
    let [red, green, blue] = look.colour.rgb();
    let [r, g, b] = look.edge_colour.rgb();
    let line = format!("#{r:02x}{g:02x}{b:02x}");
    let edge = match look.edge {
        Edge::Outline => format!(
            "-1px -1px 0 {line},1px -1px 0 {line},-1px 1px 0 {line},1px 1px 0 {line},0 0 3px {line}"
        ),
        Edge::Shadow => format!("2px 2px 3px {line}"),
        Edge::None => "none".to_owned(),
    };
    let back = match look.back {
        Back::None => "transparent",
        Back::Dim => "rgba(0,0,0,.5)",
        Back::Black => "#000",
    };
    let alpha = f32::from(look.opacity.alpha()) / 255.;
    let weight = match look.weight {
        player::SubtitleWeight::Regular => 400,
        player::SubtitleWeight::Bold => 700,
    };
    format!(
        "color:rgba({red},{green},{blue},{alpha:.2});font-weight:{weight};\
         text-shadow:{edge};background-color:{back};"
    )
}

fn said(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}

struct Element {
    video: HtmlVideoElement,
    says: RefCell<Box<dyn FnMut(PlayerEvent)>>,
    /// The browser reads HLS playlists itself.
    native_hls: bool,
    /// What reads the playlist of what plays, where the browser does not.
    hls: RefCell<Option<Hls>>,
    /// What is to play when what plays ends.
    next: RefCell<Option<LoadRequest>>,
    /// The subtitles added to what plays, in the order they came.
    subtitles: RefCell<Vec<HtmlTrackElement>>,
    /// Which of them is on, counted from 1.
    shown: Cell<Option<usize>>,
    /// How much of the bottom of the picture the window draws over, of its height.
    covered: Cell<f32>,
    /// The lines that showed when those that show were last told their place.
    told: RefCell<Vec<VttCue>>,
    /// How many times as big as a browser draws them the subtitles are to be.
    scale: Cell<f32>,
    look: Cell<player::SubtitleLook>,
    /// The rule that makes them so, once there has been one.
    sized: RefCell<Option<web_sys::Element>>,
    /// Whether it was asked to be paused. A new item starts as the last one was left.
    paused: Cell<bool>,
    buffering: Cell<bool>,
    /// Hears that the browser would not start playing.
    refused: Function,
    /// Hears what goes wrong in hls.js.
    stream_failed: Function,
}

impl Element {
    fn say(&self, event: PlayerEvent) {
        (self.says.borrow_mut())(event);
    }

    fn position(&self) -> Duration {
        time(self.video.current_time()).unwrap_or_default()
    }

    fn tracks(&self) -> Vec<Track> {
        let track = |id: usize, kind, title, language, selected| Track {
            id: TrackId(id as i64),
            kind,
            title,
            language,
            codec: None,
            notes: Default::default(),
            selected,
        };
        let mut tracks = Vec::new();
        if self.video.video_width() > 0 {
            tracks.push(track(1, TrackKind::Video, None, None, true));
        }
        // A browser plays the audio a file puts first and offers no other.
        tracks.push(track(1, TrackKind::Audio, None, None, true));
        for (at, subtitles) in self.subtitles.borrow().iter().enumerate() {
            tracks.push(track(
                at + 1,
                TrackKind::Subtitle,
                said(subtitles.label()),
                said(subtitles.srclang()),
                self.shown.get() == Some(at + 1),
            ));
        }
        tracks
    }

    /// Has the browser show the subtitles that are on and no others. Called again whenever
    /// the browser changes what it shows: it turns subtitles on by itself after they are
    /// added, by what the system is set to about captions and languages.
    fn show(&self) {
        for (at, subtitles) in self.subtitles.borrow().iter().enumerate() {
            let Some(text) = subtitles.track() else {
                continue;
            };
            let wanted = if self.shown.get() == Some(at + 1) {
                TextTrackMode::Showing
            } else {
                TextTrackMode::Disabled
            };
            // Only what differs: setting it is itself a change the browser tells of.
            if text.mode() != wanted {
                text.set_mode(wanted);
            }
        }
    }

    /// Keeps the subtitles clear of what the window draws over the bottom of the picture, by
    /// the line they are shown on: a browser draws them over the video itself, and knows
    /// nothing of what is over that. Called when that changes, and when lines come.
    // ponytail: every line of the track, wherever its file put it, and back to the browser's
    // own choice afterwards. Keep a file's own places when subtitles come that have them.
    fn place(&self) {
        // A line that shows is not always drawn where it is told to be just then: one the
        // controls came over stayed under them, and told once more it went up (Chromium,
        // seen 2026-12 in a page with no window). So nobody counts as told: the browser
        // tells of this change, and whoever shows then is told again, once.
        self.told.borrow_mut().clear();
        self.place_lines(false);
    }

    /// The same for the lines that show now only (`shown_only`), told twice over. Chromium
    /// draws a line where it was told to only if it was told while the line showed: one
    /// placed before its time is drawn at the very bottom, under the controls (seen
    /// 2026-12 in a page with no window). So each is told again as it comes: once, since
    /// being told is itself a change the browser tells of, and a line told again for that
    /// is told without end (a million times in ten seconds, seen the same month, with the
    /// page too busy to keep time).
    fn place_lines(&self, shown_only: bool) {
        // Lines are counted from the bottom, the last being -1, and a line is no less than
        // a twentieth of the picture's shorter side: so big do browsers draw the letters,
        // times what was asked for. Of its height that is less where it stands upright,
        // a phone's, and more lines are clear of what covers the bottom.
        let (wide, high) = (self.video.client_width(), self.video.client_height());
        let shorter = if high > 0 {
            f64::from(wide.min(high)) / f64::from(high)
        } else {
            1.
        };
        let line = 0.05 * shorter * f64::from(self.scale.get());
        // Clear of what covers the bottom, and as high as was asked: the more of the two.
        let clear = self.covered.get().max(self.look.get().position.raised());
        let lines = (f64::from(clear) / line).ceil();
        // The lines that show now: the next time says which of them came since.
        let mut showing = Vec::new();
        for subtitles in self.subtitles.borrow().iter() {
            // Subtitles that are off have no lines to speak of.
            let cues = subtitles.track().and_then(|text| {
                if shown_only {
                    text.active_cues()
                } else {
                    text.cues()
                }
            });
            let Some(cues) = cues else {
                continue;
            };
            for at in 0..cues.length() {
                let Some(cue) = cues.get(at) else {
                    continue;
                };
                let told = shown_only && self.told.borrow().contains(&cue);
                if told {
                    // It showed already when lines were last told their place.
                } else if lines > 0. {
                    // Told something else first: the same place again is nothing told.
                    if shown_only {
                        cue.set_line_auto_keyword(AutoKeyword::Auto);
                    }
                    cue.set_line_f64(-1. - lines);
                } else {
                    cue.set_line_auto_keyword(AutoKeyword::Auto);
                }
                if shown_only {
                    showing.push(cue);
                }
            }
        }
        if shown_only {
            self.told.replace(showing);
        }
    }

    /// Has the browser draw subtitles as big as asked, and looking as asked: by a rule in
    /// the page, which is the one way to tell it. The video fills the page, so a twentieth
    /// of the page's height is what a browser takes by itself; with no size asked the
    /// rule says none, and the browser's own choice of it stands.
    fn size(&self) {
        let scale = self.scale.get();
        let look = cue(self.look.get());
        let mut sized = self.sized.borrow_mut();
        if sized.is_none() {
            let rule = document().ok().and_then(|document| {
                let rule = document.create_element("style").ok()?;
                document.body()?.append_child(&rule).ok()?;
                Some(rule)
            });
            *sized = rule;
        }
        if let Some(rule) = sized.as_ref() {
            let size = if scale == 1. {
                String::new()
            } else {
                format!("font-size:calc(5vmin*{scale:.2});")
            };
            let says = format!("video::cue{{{size}{look}}}");
            rule.set_text_content(Some(&says));
        }
    }

    /// Starts an item in place of whatever played.
    fn start(&self, request: LoadRequest) -> Result<()> {
        self.leave();
        let mut url = request.url;
        let from = request.start.as_secs_f64();
        // Headers cannot be sent for what an element fetches; a server's addresses for a
        // browser need none.
        if url.path().ends_with(".m3u8") && !self.native_hls {
            let config = js_sys::Object::new();
            if from > 0. {
                let _ = Reflect::set(&config, &"startPosition".into(), &from.into());
            }
            let hls = Hls::new(&config).map_err(|_| {
                PlayerError(
                    "this browser needs hls.js to play converted video, and the page has not \
                     loaded it"
                        .to_owned(),
                )
            })?;
            hls.on("hlsError", &self.stream_failed);
            hls.load_source(url.as_str());
            hls.attach_media(&self.video);
            *self.hls.borrow_mut() = Some(hls);
        } else {
            if from > 0. {
                // A media fragment: the browser starts there.
                url.set_fragment(Some(&format!("t={from}")));
            }
            self.video.set_src(url.as_str());
        }
        if !self.paused.get() {
            self.play();
        }
        Ok(())
    }

    fn play(&self) {
        // A browser may refuse to play what nobody pressed or clicked anything for. Its answer
        // comes later.
        if let Ok(playing) = self.video.play() {
            let catch = Reflect::get(&playing, &"catch".into());
            if let Some(catch) = catch
                .ok()
                .and_then(|catch| catch.dyn_into::<Function>().ok())
            {
                let _ = catch.call1(&playing, &self.refused);
            }
        }
    }

    /// Lets go of what played: what read its playlist, and its subtitles.
    fn leave(&self) {
        if let Some(hls) = self.hls.borrow_mut().take() {
            hls.destroy();
        }
        for subtitles in self.subtitles.borrow_mut().drain(..) {
            subtitles.remove();
        }
        self.shown.set(None);
        self.buffering.set(false);
    }

    /// Empties the element. The browser does not say that as a pause.
    fn empty(&self) {
        self.leave();
        let _ = self.video.remove_attribute("src");
        self.video.load();
    }

    fn moved(&self) {
        self.say(PlayerEvent::PositionChanged {
            pos: self.position(),
            at: Instant::now(),
        });
    }

    fn sized(&self) {
        let (width, height) = (self.video.video_width(), self.video.video_height());
        if width > 0 && height > 0 {
            self.say(PlayerEvent::VideoParams(VideoParams { width, height }));
        }
    }

    fn stalled(&self, stalled: bool) {
        if self.buffering.replace(stalled) != stalled {
            self.say(PlayerEvent::Buffering(stalled));
        }
    }

    fn failed(&self, why: String) {
        self.say(PlayerEvent::Error(PlayerError(why)));
        self.say(PlayerEvent::EndOfFile {
            reason: EndReason::Error,
        });
    }

    /// Something happened to the element.
    fn heard(&self, name: &str) {
        match name {
            "loadedmetadata" => {
                self.say(PlayerEvent::Loaded {
                    duration: time(self.video.duration()),
                    tracks: self.tracks(),
                });
                self.sized();
            }
            "resize" => self.sized(),
            "timeupdate" => self.moved(),
            // At its end a browser pauses what plays. That is said as the end, below.
            "pause" if self.video.ended() => {}
            "play" | "pause" => self.say(PlayerEvent::Paused(self.video.paused())),
            "waiting" => self.stalled(true),
            "playing" | "canplay" => self.stalled(false),
            "seeked" => {
                self.say(PlayerEvent::Seeked);
                self.moved();
            }
            "ended" => {
                self.say(PlayerEvent::EndOfFile {
                    reason: EndReason::Eof,
                });
                let next = self.next.borrow_mut().take();
                if let Some(Err(PlayerError(why))) = next.map(|next| self.start(next)) {
                    self.failed(why);
                }
            }
            "error" => {
                let error = self.video.error();
                let (code, why) =
                    error.map_or((0, String::new()), |error| (error.code(), error.message()));
                self.failed(format!("the browser could not play this ({code}) {why}"));
            }
            _ => {}
        }
    }
}

/// Has `heard` called whenever `on` tells of `name`, and returns what listens, to stop it by.
/// That keeps no player alive, and outlives one without harm.
fn hear(
    this: &Rc<Element>,
    on: &EventTarget,
    name: &'static str,
    heard: fn(&Element, &str),
) -> Function {
    let this = Rc::downgrade(this);
    let ear: Function = Closure::<dyn FnMut()>::new(move || {
        if let Some(this) = this.upgrade() {
            heard(&this, name);
        }
    })
    .into_js_value()
    .unchecked_into();
    let _ = on.add_event_listener_with_callback(name, &ear);
    ear
}

/// A player over the browser's `<video>` element. It makes the element at once and puts it
/// into the page when a surface is attached; sound needs no page.
pub struct HtmlPlayer {
    element: Rc<Element>,
    /// What the element and its list of subtitles are listened to with, to stop listening.
    listeners: Vec<(EventTarget, &'static str, Function)>,
}

// SAFETY: there is one thread (the `compile_error` above sees to it), so nothing is ever sent
// anywhere.
unsafe impl Send for HtmlPlayer {}

impl HtmlPlayer {
    /// A player that tells `says` what happens.
    pub fn new(says: impl FnMut(PlayerEvent) + 'static) -> Result<Self> {
        let video: HtmlVideoElement = document()?
            .create_element("video")
            .ok()
            .and_then(|element| element.dyn_into().ok())
            .ok_or_else(|| PlayerError("the page gave no video element".to_owned()))?;
        // Asked for as a page's own requests are: subtitles from another address than the
        // page's are only shown when fetched so, and then the film has to be too.
        video.set_cross_origin(Some("anonymous"));
        let _ = video.set_attribute("playsinline", "");
        video.style().set_css_text(
            "position:fixed;top:0;left:0;width:100%;height:100%;object-fit:contain;\
             background:#000;z-index:0",
        );
        let native_hls = !video
            .can_play_type("application/vnd.apple.mpegurl")
            .is_empty();

        // What the browser calls keeps no player alive, and outlives one without harm.
        let element = Rc::new_cyclic(|this: &Weak<Element>| {
            let refused = {
                let this = this.clone();
                Closure::<dyn FnMut(JsValue)>::new(move |_| {
                    let Some(this) = this.upgrade() else { return };
                    // Refused, and not merely overtaken by the next item.
                    if this.video.paused() {
                        this.paused.set(true);
                        this.say(PlayerEvent::Paused(true));
                    }
                })
            };
            let stream_failed = {
                let this = this.clone();
                Closure::<dyn FnMut(JsValue, JsValue)>::new(move |_, data: JsValue| {
                    let Some(this) = this.upgrade() else { return };
                    let field = |name: &str| Reflect::get(&data, &name.into()).ok();
                    // What is not fatal, hls.js gets over by itself.
                    if field("fatal").and_then(|fatal| fatal.as_bool()) == Some(true) {
                        let details = field("details").and_then(|details| details.as_string());
                        this.failed(format!(
                            "the stream stopped ({})",
                            details.unwrap_or_default()
                        ));
                    }
                })
            };
            Element {
                video,
                says: RefCell::new(Box::new(says)),
                native_hls,
                hls: RefCell::new(None),
                next: RefCell::new(None),
                subtitles: RefCell::new(Vec::new()),
                shown: Cell::new(None),
                covered: Cell::new(0.),
                told: RefCell::new(Vec::new()),
                scale: Cell::new(1.),
                look: Cell::new(player::SubtitleLook::default()),
                sized: RefCell::new(None),
                paused: Cell::new(false),
                buffering: Cell::new(false),
                refused: refused.into_js_value().unchecked_into(),
                stream_failed: stream_failed.into_js_value().unchecked_into(),
            }
        });
        let video: &EventTarget = &element.video;
        let mut listeners: Vec<_> = HEARD
            .into_iter()
            .map(|name| {
                (
                    video.clone(),
                    name,
                    hear(&element, video, name, Element::heard),
                )
            })
            .collect();
        if let Some(texts) = element.video.text_tracks() {
            let texts: EventTarget = texts.into();
            let ear = hear(&element, &texts, "change", |this, _| this.show());
            listeners.push((texts, "change", ear));
        }
        Ok(Self { element, listeners })
    }
}

impl Player for HtmlPlayer {
    fn load(&mut self, request: LoadRequest) -> Result<()> {
        *self.element.next.borrow_mut() = None;
        self.element.start(request)
    }

    fn append(&mut self, request: LoadRequest) -> Result<()> {
        // ponytail: the next item is opened when this one ends, with the gap that makes. Open
        // it ahead of time in a second element when the gap matters.
        *self.element.next.borrow_mut() = Some(request);
        Ok(())
    }

    fn clear_appended(&mut self) {
        *self.element.next.borrow_mut() = None;
    }

    fn set_paused(&mut self, paused: bool) {
        self.element.paused.set(paused);
        if paused {
            let _ = self.element.video.pause();
        } else {
            self.element.play();
        }
    }

    fn seek(&mut self, SeekTarget(to): SeekTarget) {
        self.element.video.set_current_time(to.as_secs_f64());
    }

    fn set_rate(&mut self, rate: f64) {
        // Both: a browser goes back to the default one with every new item.
        self.element.video.set_default_playback_rate(rate);
        self.element.video.set_playback_rate(rate);
    }

    fn set_volume(&mut self, volume: f32) {
        self.element
            .video
            .set_volume(f64::from(volume.clamp(0., 1.)));
    }

    fn set_muted(&mut self, muted: bool) {
        self.element.video.set_muted(muted);
    }

    fn select_track(&mut self, kind: TrackKind, id: Option<TrackId>) {
        // Only subtitles: a browser plays the one picture and the one audio it picked.
        if kind != TrackKind::Subtitle {
            return;
        }
        let id = id.and_then(|TrackId(id)| usize::try_from(id).ok());
        self.element.shown.set(id);
        self.element.show();
        self.element.place();
        self.element
            .say(PlayerEvent::TracksChanged(self.element.tracks()));
    }

    fn add_external_subtitle(&mut self, url: Url, meta: SubMeta) {
        let made = document().ok().and_then(|document| {
            let track = document.create_element("track").ok()?;
            track.dyn_into::<HtmlTrackElement>().ok()
        });
        let Some(subtitles) = made else {
            return;
        };
        subtitles.set_kind("subtitles");
        subtitles.set_label(meta.title.as_deref().unwrap_or_default());
        subtitles.set_srclang(meta.language.as_deref().unwrap_or_default());
        subtitles.set_src(url.as_str());
        // Its lines are there once its file is, which is fetched when it is first shown.
        hear(&self.element, &subtitles, "load", |this, _| this.place());
        hear(&self.element, &subtitles, "cuechange", |this, _| {
            this.place_lines(true);
        });
        if self.element.video.append_child(&subtitles).is_err() {
            return;
        }
        let at = {
            let mut all = self.element.subtitles.borrow_mut();
            all.push(subtitles);
            all.len()
        };
        if meta.selected {
            self.element.shown.set(Some(at));
        }
        self.element.show();
        self.element
            .say(PlayerEvent::TracksChanged(self.element.tracks()));
    }

    fn set_covered_bottom(&mut self, fraction: f32) {
        self.element.covered.set(fraction);
        self.element.place();
    }

    fn set_subtitle_scale(&mut self, times: f32) {
        self.element.scale.set(times);
        self.element.size();
        // A line is as high as its letters: how many keep clear of the controls changes.
        self.element.place();
    }

    fn set_subtitle_look(&mut self, look: player::SubtitleLook) {
        self.element.look.set(look);
        self.element.size();
        // How high the lines stand is of the look too.
        self.element.place();
    }

    fn attach_surface(&mut self, surface: VideoSurface) -> Result<()> {
        if surface != VideoSurface::Dom {
            return Err(PlayerError(
                "a browser shows video in its page and nowhere else".to_owned(),
            ));
        }
        let body = document()?
            .body()
            .ok_or_else(|| PlayerError("the page has no body".to_owned()))?;
        // First in the page: under the window's canvas, which the page keeps above it.
        body.insert_before(&self.element.video, body.first_child().as_ref())
            .map_err(|_| PlayerError("the video could not be put into the page".to_owned()))?;
        Ok(())
    }

    fn detach_surface(&mut self) {
        self.element.video.remove();
    }

    fn stop(&mut self) {
        *self.element.next.borrow_mut() = None;
        self.element.empty();
    }

    fn snapshot(&self) -> PlayerSnapshot {
        PlayerSnapshot {
            position: self.element.position(),
            at: Instant::now(),
            paused: self.element.video.paused(),
            rate: self.element.video.playback_rate(),
        }
    }

    fn late_frames(&self) -> Option<LateFrames> {
        let quality = self.element.video.get_video_playback_quality();
        Some(LateFrames {
            dropped: u64::from(quality.dropped_video_frames()),
            // A browser does not count those.
            delayed: 0,
        })
    }

    fn capabilities(&self) -> PlayerCapabilities {
        let plays = |kind: &str| !self.element.video.can_play_type(kind).is_empty();
        if self.element.native_hls {
            formats::capabilities(&plays, Some(&plays))
        } else if Hls::is_supported().unwrap_or(false) {
            let feeds = |kind: &str| web_sys::MediaSource::is_type_supported(kind);
            formats::capabilities(&plays, Some(&feeds))
        } else {
            formats::capabilities(&plays, None)
        }
    }
}

impl Drop for HtmlPlayer {
    fn drop(&mut self) {
        let video = &self.element.video;
        for (on, name, heard) in &self.listeners {
            let _ = on.remove_event_listener_with_callback(name, heard);
        }
        self.element.empty();
        video.remove();
    }
}
