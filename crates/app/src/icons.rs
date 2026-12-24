//! The few small pictures the programs' own controls need, built into them.

use crate::{size::sized, theme};
use gpui::{
    Animation, AnimationExt as _, AssetSource, IntoElement, SharedString, Styled as _, Svg,
    Transformation, percentage, rgb, svg,
};
use std::{borrow::Cow, time::Duration};

/// The sign that turns while something is waited for, `points` across.
pub fn turning(points: f32) -> impl IntoElement {
    Icon::Turning
        .element()
        .size(sized(points))
        .text_color(rgb(theme::TEXT))
        .with_animation(
            "turning",
            Animation::new(Duration::from_secs(1)).repeat(),
            |icon, turned| icon.with_transformation(Transformation::rotate(percentage(turned))),
        )
}

#[derive(Clone, Copy)]
pub enum Icon {
    Play,
    Pause,
    Volume,
    Muted,
    Fullscreen,
    Windowed,
    Back,
    /// Seen, done.
    Check,
    Audio,
    Subtitles,
    Next,
    Previous,
    Heart,
    Quality,
    Search,
    More,
    Up,
    Again,
    /// A step back through what plays, and one forward.
    Rewind,
    Forward,
    /// Turns while something is waited for.
    Turning,
    /// What there is to know about something: the way to its page.
    About,
    Folder,
}

const FILES: &[(&str, &str)] = &[
    ("play.svg", include_str!("../icons/play.svg")),
    ("pause.svg", include_str!("../icons/pause.svg")),
    ("volume.svg", include_str!("../icons/volume.svg")),
    ("muted.svg", include_str!("../icons/muted.svg")),
    ("fullscreen.svg", include_str!("../icons/fullscreen.svg")),
    ("windowed.svg", include_str!("../icons/windowed.svg")),
    ("back.svg", include_str!("../icons/back.svg")),
    ("check.svg", include_str!("../icons/check.svg")),
    ("audio.svg", include_str!("../icons/audio.svg")),
    ("subtitles.svg", include_str!("../icons/subtitles.svg")),
    ("next.svg", include_str!("../icons/next.svg")),
    ("previous.svg", include_str!("../icons/previous.svg")),
    ("heart.svg", include_str!("../icons/heart.svg")),
    ("quality.svg", include_str!("../icons/quality.svg")),
    ("search.svg", include_str!("../icons/search.svg")),
    ("more.svg", include_str!("../icons/more.svg")),
    ("up.svg", include_str!("../icons/up.svg")),
    ("again.svg", include_str!("../icons/again.svg")),
    ("rewind.svg", include_str!("../icons/rewind.svg")),
    ("forward.svg", include_str!("../icons/forward.svg")),
    ("turning.svg", include_str!("../icons/turning.svg")),
    ("about.svg", include_str!("../icons/about.svg")),
    ("folder.svg", include_str!("../icons/folder.svg")),
];

impl Icon {
    /// The icon as an element. It takes the text colour; the caller gives it a size.
    pub fn element(self) -> Svg {
        svg().path(match self {
            Self::Play => "play.svg",
            Self::Pause => "pause.svg",
            Self::Volume => "volume.svg",
            Self::Muted => "muted.svg",
            Self::Fullscreen => "fullscreen.svg",
            Self::Windowed => "windowed.svg",
            Self::Back => "back.svg",
            Self::Check => "check.svg",
            Self::Audio => "audio.svg",
            Self::Subtitles => "subtitles.svg",
            Self::Next => "next.svg",
            Self::Previous => "previous.svg",
            Self::Heart => "heart.svg",
            Self::Quality => "quality.svg",
            Self::Search => "search.svg",
            Self::More => "more.svg",
            Self::Up => "up.svg",
            Self::Again => "again.svg",
            Self::Rewind => "rewind.svg",
            Self::Forward => "forward.svg",
            Self::Turning => "turning.svg",
            Self::About => "about.svg",
            Self::Folder => "folder.svg",
        })
    }
}

/// Where GPUI finds the icons.
pub(crate) struct Icons;

impl AssetSource for Icons {
    fn load(&self, path: &str) -> gpui::Result<Option<Cow<'static, [u8]>>> {
        Ok(FILES
            .iter()
            .find(|(name, _)| *name == path)
            .map(|(_, picture)| Cow::Borrowed(picture.as_bytes())))
    }

    fn list(&self, _: &str) -> gpui::Result<Vec<SharedString>> {
        Ok(FILES.iter().map(|(name, _)| (*name).into()).collect())
    }
}
