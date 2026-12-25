//! How subtitles look: picked in the player's list of them, the same for whatever plays
//! next, and kept between runs where a program says where (docs/decisions/0069).

use futures::{StreamExt as _, channel::mpsc};
use gpui::{App, Global};
use platform::storage::KvStore;
pub use player::{SubtitleBack, SubtitleColour, SubtitleEdge, SubtitleLook};

/// Under what the look is kept.
const KEPT: &str = "subtitles";

/// What there is to pick from, each with the name a list says and a file keeps.
pub const COLOURS: [(SubtitleColour, &str); 4] = [
    (SubtitleColour::White, "White"),
    (SubtitleColour::Yellow, "Yellow"),
    (SubtitleColour::Cyan, "Cyan"),
    (SubtitleColour::Green, "Green"),
];
pub const EDGES: [(SubtitleEdge, &str); 3] = [
    (SubtitleEdge::Outline, "Outline"),
    (SubtitleEdge::Shadow, "Shadow"),
    (SubtitleEdge::None, "None"),
];
pub const BACKS: [(SubtitleBack, &str); 3] = [
    (SubtitleBack::None, "None"),
    (SubtitleBack::Dim, "Dim"),
    (SubtitleBack::Black, "Black"),
];

/// What `of` is called.
pub fn name<T: Copy + PartialEq>(all: &[(T, &'static str)], of: T) -> &'static str {
    let found = all.iter().find(|(one, _)| *one == of);
    found.map_or("", |(_, name)| name)
}

/// The one after `of`, or before it, and round.
pub fn beside<T: Copy + PartialEq>(all: &[(T, &'static str)], of: T, forward: bool) -> T {
    let at = all.iter().position(|(one, _)| *one == of).unwrap_or(0);
    let step = if forward { 1 } else { all.len() - 1 };
    all[(at + step) % all.len()].0
}

/// The one called `word`, however it is written.
fn called<T: Copy>(all: &[(T, &'static str)], word: Option<&str>) -> Option<T> {
    let found = all
        .iter()
        .find(|(_, name)| word.is_some_and(|word| word.eq_ignore_ascii_case(name)));
    found.map(|(one, _)| *one)
}

/// As it is kept: three words.
fn kept(look: SubtitleLook) -> String {
    let (colour, edge, back) = (
        name(&COLOURS, look.colour),
        name(&EDGES, look.edge),
        name(&BACKS, look.back),
    );
    format!("{colour} {edge} {back}").to_lowercase()
}

/// What was kept, and for each word that cannot be read what nobody picked.
fn from_kept(text: &str) -> SubtitleLook {
    let mut words = text.split_whitespace();
    SubtitleLook {
        colour: called(&COLOURS, words.next()).unwrap_or_default(),
        edge: called(&EDGES, words.next()).unwrap_or_default(),
        back: called(&BACKS, words.next()).unwrap_or_default(),
    }
}

struct Picked(SubtitleLook);

impl Global for Picked {}

/// What was picked, and white letters with a dark line around them while nothing was.
pub fn picked(cx: &App) -> SubtitleLook {
    cx.try_global::<Picked>()
        .map(|picked| picked.0)
        .unwrap_or_default()
}

/// Takes `look` for what plays from now on: what plays is drawn again to take it.
pub fn pick(look: SubtitleLook, cx: &mut App) {
    if picked(cx) != look {
        cx.set_global(Picked(look));
        cx.refresh_windows();
    }
}

/// Takes the look an earlier run kept in `values`, and keeps there whatever is picked
/// from then on.
pub fn keep(values: impl KvStore + 'static, cx: &mut App) {
    cx.spawn(async move |cx| {
        match values.get(KEPT).await {
            Ok(Some(kept)) => cx.update(|cx| pick(from_kept(&kept), cx)),
            Ok(None) => {}
            Err(problem) => log::warn!("how subtitles looked before could not be read: {problem}"),
        }
        let (changed, mut changes) = mpsc::unbounded();
        cx.update(|cx| {
            cx.observe_global::<Picked>(move |cx| {
                changed.unbounded_send(picked(cx)).ok();
            })
            .detach();
        });
        while let Some(look) = changes.next().await {
            if let Err(problem) = values.set(KEPT, &kept(look)).await {
                log::warn!("how subtitles look was not kept: {problem}");
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;
    use platform::storage::MemoryStore;
    use std::rc::Rc;

    #[gpui::test]
    fn the_look_picked_is_kept_and_the_next_run_takes_it(cx: &mut TestAppContext) {
        let values = Rc::new(MemoryStore::new());
        cx.update(|cx| keep(values.clone(), cx));
        cx.run_until_parked();
        assert_eq!(cx.update(|cx| picked(cx)), SubtitleLook::default());

        let yellow = SubtitleLook {
            colour: SubtitleColour::Yellow,
            edge: SubtitleEdge::Shadow,
            back: SubtitleBack::Dim,
        };
        cx.update(|cx| pick(yellow, cx));
        cx.run_until_parked();
        let kept = cx.foreground_executor().block_test(values.get(KEPT));
        assert_eq!(kept, Ok(Some("yellow shadow dim".to_owned())));

        // Another run, with the same things kept.
        let next = TestAppContext::single();
        next.update(|cx| keep(values.clone(), cx));
        next.run_until_parked();
        assert_eq!(next.update(|cx| picked(cx)), yellow);
    }

    #[test]
    fn a_word_that_cannot_be_read_is_what_nobody_picked() {
        let read = from_kept("Cyan nonsense black and more");
        assert_eq!(read.colour, SubtitleColour::Cyan);
        assert_eq!(read.edge, SubtitleEdge::default());
        assert_eq!(read.back, SubtitleBack::Black);
        assert_eq!(from_kept(""), SubtitleLook::default());
    }

    #[test]
    fn picking_goes_round_both_ways() {
        assert_eq!(
            beside(&EDGES, SubtitleEdge::None, true),
            SubtitleEdge::Outline
        );
        assert_eq!(
            beside(&EDGES, SubtitleEdge::Outline, false),
            SubtitleEdge::None
        );
        assert_eq!(name(&BACKS, SubtitleBack::Dim), "Dim");
    }
}
