//! What Blitfin has to set (docs/decisions/0073): its rows on the screen both programs
//! have (`app::settings`), and the picture the line of subtitles there stands on.

use crate::{
    answers::Asked,
    browse,
    server::{self, Connection},
};
use app::{
    Icon,
    settings::{self, Row, Section, Settings},
};
use domain::{ImageKind, ItemKind, MediaItem};
use gpui::{Context, Image};
use images::ImageRequest;
use std::{cell::Cell, rc::Rc, sync::Arc};

/// The rows that are Blitfin's own, each by what a run names it by, what it is called and
/// what it says it does.
const QUALITY: [&str; 3] = [
    "set-quality",
    "Video quality",
    "The biggest picture a video plays at: 4K, 1080p (Full HD), 720p (HD) or 480p. The server \
     makes a bigger one smaller, which costs it work. Original plays every file as it is.",
];
const SKIPS: [&str; 3] = [
    "set-skips",
    "Skip intros and credits",
    "Goes past intros, recaps and credits without asking, where the server knows of them. \
     Off, a button offers to skip each.",
];
const GOES_ON: [&str; 3] = [
    "set-goes-on",
    "Play the next episode",
    "At the end of an episode the next one starts by itself. Off, the episode stays at its \
     end and the next one waits to be asked for.",
];
const STEP: [&str; 3] = [
    "set-step",
    "Jump back and forward",
    "How far left and right go in what plays, and a controller's ways to move.",
];
const PASSTHROUGH: [&str; 3] = [
    "set-passthrough",
    "Pass surround sound through",
    "Hands Dolby and DTS sound to the audio device as it is, for a receiver or a sound bar \
     to decode. Leave it off for headphones and plain speakers.",
];
const CLEAR: [&str; 3] = [
    "set-clear",
    "Clear what is kept",
    "Takes away the pictures and the server's answers kept on this device to start quicker. \
     Everything is fetched again when it is needed. Nothing that was set here is lost, and \
     nobody is signed out.",
];

/// Everything there is to set, a section to a name: what is about playing, what is about
/// subtitles, and what is about neither. Nobody is offered sound passed through where no
/// player does it (`passes`).
fn sections(connection: &Connection, passes: bool) -> Vec<Section> {
    // Each row asks the connection, and tells it: a copy to each.
    let of = || connection.clone();
    let (is, set) = (of(), of());
    // Listed the highest first, as the player lists them.
    let quality = Row::several(
        QUALITY[0],
        QUALITY[1],
        QUALITY[2],
        move |_| is.qualities(),
        move |at, _| set.set_quality(at),
    )
    .most_first();
    let (is, set) = (of(), of());
    let skips = Row::switch(
        SKIPS[0],
        SKIPS[1],
        SKIPS[2],
        move |_| is.skips(),
        move |on, _| set.set_skips(on),
    );
    let (is, set) = (of(), of());
    let goes_on = Row::switch(
        GOES_ON[0],
        GOES_ON[1],
        GOES_ON[2],
        move |_| is.goes_on(),
        move |on, _| set.set_goes_on(on),
    );
    let (is, set) = (of(), of());
    let step = Row::several(
        STEP[0],
        STEP[1],
        STEP[2],
        move |_| {
            let names = server::STEPS.map(|seconds| format!("{seconds} seconds"));
            let at = server::STEPS.iter().position(|one| *one == is.step());
            (names.to_vec(), at.unwrap_or(0))
        },
        move |at, _| set.set_step(server::STEPS[at.min(server::STEPS.len() - 1)]),
    );
    let (is, set) = (of(), of());
    let passthrough = Row::switch(
        PASSTHROUGH[0],
        PASSTHROUGH[1],
        PASSTHROUGH[2],
        move |_| is.passthrough(),
        move |on, _| set.set_passthrough(on),
    );
    let playback = [quality, skips, goes_on, step].into_iter();
    let playback = playback.chain(passes.then_some(passthrough)).collect();
    // What is kept was taken away since this was opened.
    let cleared = Rc::new(Cell::new(false));
    let (was, clears) = (cleared.clone(), of());
    let clear = Row::does(
        CLEAR[0],
        CLEAR[1],
        CLEAR[2],
        move |_| match was.get() {
            true => ("Cleared", true),
            false => ("Pictures and answers", false),
        },
        move |cx| {
            let (clearing, cleared) = (clears.clear_kept(), cleared.clone());
            cx.spawn(async move |cx| {
                clearing.await;
                cleared.set(true);
                cx.update(|cx| cx.refresh_windows());
            })
            .detach();
        },
    );
    // Whose settings these are, and of what: under what is about neither playing nor
    // subtitles.
    let (server, user) = connection.who();
    let version = env!("CARGO_PKG_VERSION");
    let general = Section::new("General", Icon::Options, vec![settings::size_row(), clear])
        .under(format!("Blitfin {version} · {user} on {server}"));
    vec![
        Section::new("Playback", Icon::Play, playback),
        settings::subtitle_section(),
        general,
    ]
}

/// The picture of `item` that goes across: its backdrop, or a still of an episode.
fn across(item: &MediaItem) -> Option<ImageRequest> {
    let still = (item.kind == ItemKind::Episode).then_some(item.primary_image.as_ref());
    let backdrop = item.backdrop_image.as_ref();
    let (image, kind) = backdrop
        .map(|image| (image, ImageKind::Backdrop))
        .or(still.flatten().map(|image| (image, ImageKind::Primary)))?;
    let (item, tag) = (image.item.clone(), image.tag.clone());
    Some(ImageRequest::new(item, kind, tag, settings::PLATE))
}

/// The screen with all that Blitfin has to set. Its line of subtitles stands on a picture
/// of the user's own once that is there: the first that goes across of what home shows,
/// which is kept from when home was shown. Without one it stands on the screen's own plate.
pub(crate) fn new(connection: Connection, cx: &mut Context<Settings>) -> Settings {
    let images = browse::pictures(&connection, cx);
    let kept = connection.kept(Asked::home());
    let sections = sections(&connection, app::passes_sound());
    cx.spawn(async move |this, cx| {
        let Ok(images) = images else {
            return;
        };
        let shelves = match kept.await {
            Some(shelves) => shelves,
            None => connection.home().await.unwrap_or_default(),
        };
        let all = shelves.iter().flat_map(|(_, items)| items);
        let Some(request) = all.filter_map(across).next() else {
            return;
        };
        let fetched = images.get(&request).await.and_then(|picture| {
            let format = browse::format(&picture).ok_or("not a kind of picture this can show")?;
            Ok(Arc::new(Image::from_bytes(format, picture)))
        });
        match fetched {
            Ok(plate) => {
                let _ = this.update(cx, |this, cx| this.stand_on(plate, cx));
            }
            // The line stands on the plate there was.
            Err(problem) => {
                log::warn!("a picture for the subtitles could not be loaded: {problem}");
            }
        }
    })
    .detach();
    Settings::new(sections, cx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_of_its_own_says_what_it_does_and_goes_by_a_name_of_its_own() {
        let own = [QUALITY, SKIPS, GOES_ON, STEP, PASSTHROUGH, CLEAR];
        for [name, label, says] in own {
            assert!(!label.is_empty() && says.ends_with('.'), "{name}");
        }
        // No two go by one name, those both programs have included: a run finds each by
        // its own.
        let shared = settings::subtitle_section();
        let shared = shared.rows().iter().map(|row| row.words().0);
        let mut names: Vec<&str> = own.iter().map(|row| row[0]).chain(shared).collect();
        names.push(settings::size_row().words().0);
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
