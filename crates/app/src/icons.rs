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

/// The icons, each with the file it is drawn from, written once.
macro_rules! icons {
    ($($(#[$doc:meta])* $name:ident => $file:literal),* $(,)?) => {
        #[derive(Clone, Copy)]
        pub enum Icon {
            $($(#[$doc])* $name),*
        }

        const FILES: &[(&str, &str)] = &[
            $(($file, include_str!(concat!("../icons/", $file)))),*
        ];

        impl Icon {
            fn file(self) -> &'static str {
                match self {
                    $(Self::$name => $file),*
                }
            }
        }
    };
}

icons! {
    Play => "play.svg",
    Pause => "pause.svg",
    Volume => "volume.svg",
    Muted => "muted.svg",
    Fullscreen => "fullscreen.svg",
    Windowed => "windowed.svg",
    /// A phone turned on its side.
    Turn => "turn.svg",
    Back => "back.svg",
    /// On through a list, or into what a row leads to.
    Forth => "forth.svg",
    Down => "down.svg",
    Up => "up.svg",
    /// Seen, done, picked.
    Check => "check.svg",
    Plus => "plus.svg",
    Close => "close.svg",
    Audio => "audio.svg",
    Subtitles => "subtitles.svg",
    Next => "next.svg",
    Previous => "previous.svg",
    Heart => "heart.svg",
    Star => "star.svg",
    Quality => "quality.svg",
    Search => "search.svg",
    More => "more.svg",
    Again => "again.svg",
    /// A step back through what plays, and one forward.
    Rewind => "rewind.svg",
    Forward => "forward.svg",
    /// Over a stretch that need not be watched.
    Skip => "skip.svg",
    /// Turns while something is waited for.
    Turning => "turning.svg",
    /// What there is to know about something: the way to its page.
    About => "about.svg",
    Folder => "folder.svg",
    Film => "film.svg",
    Filter => "filter.svg",
    Sort => "sort.svg",
    Speed => "speed.svg",
    /// What can be set about what plays.
    Options => "options.svg",
    User => "user.svg",
    Users => "users.svg",
    /// Signing out.
    Leave => "leave.svg",
    /// What the keys do.
    Keys => "keys.svg",
    /// How big things are drawn.
    Size => "size.svg",
    Server => "server.svg",
    /// Signing in by a code.
    Code => "code.svg",
    /// Showing what is hidden.
    Eye => "eye.svg",
    Home => "home.svg",
    Clock => "clock.svg",
    /// Taking away what was typed last.
    Erase => "erase.svg",
}

impl Icon {
    /// The icon as an element. It takes the text colour; the caller gives it a size.
    pub fn element(self) -> Svg {
        svg().path(self.file())
    }

    /// The same, `points` across and in `colour`: an icon does not take the colour of the
    /// words it stands among.
    pub fn sized(self, points: f32, colour: u32) -> Svg {
        self.element()
            .size(sized(points))
            .flex_none()
            .text_color(rgb(colour))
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
