//! How subtitles look: picked in the player's list of them, the same for whatever plays
//! next, and kept between runs where a program says where (docs/decisions/0069).

use futures::{StreamExt as _, channel::mpsc};
use gpui::{App, Global};
use platform::storage::KvStore;
pub use player::{
    SubtitleBack, SubtitleColour, SubtitleEdge, SubtitleEdgeColour, SubtitleLook, SubtitleOpacity,
    SubtitlePosition, SubtitleWeight,
};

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
pub const EDGE_COLOURS: [(SubtitleEdgeColour, &str); 5] = [
    (SubtitleEdgeColour::Black, "Black"),
    (SubtitleEdgeColour::Grey, "Grey"),
    (SubtitleEdgeColour::White, "White"),
    (SubtitleEdgeColour::Red, "Red"),
    (SubtitleEdgeColour::Blue, "Blue"),
];
pub const BACKS: [(SubtitleBack, &str); 3] = [
    (SubtitleBack::None, "None"),
    (SubtitleBack::Dim, "Dim"),
    (SubtitleBack::Black, "Black"),
];
pub const WEIGHTS: [(SubtitleWeight, &str); 2] = [
    (SubtitleWeight::Regular, "Regular"),
    (SubtitleWeight::Bold, "Bold"),
];
/// From least to most, as a row is set from left to right.
pub const OPACITIES: [(SubtitleOpacity, &str); 3] = [
    (SubtitleOpacity::Half, "50%"),
    (SubtitleOpacity::ThreeQuarters, "75%"),
    (SubtitleOpacity::Full, "100%"),
];
pub const POSITIONS: [(SubtitlePosition, &str); 3] = [
    (SubtitlePosition::Bottom, "Bottom"),
    (SubtitlePosition::Raised, "Raised"),
    (SubtitlePosition::High, "High"),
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

/// One of the things there are to pick about how subtitles look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Colour,
    Opacity,
    Weight,
    Edge,
    EdgeColour,
    Back,
    Position,
}

impl Part {
    /// In the order they are listed.
    pub const ALL: [Self; 7] = [
        Self::Colour,
        Self::Opacity,
        Self::Weight,
        Self::Edge,
        Self::EdgeColour,
        Self::Back,
        Self::Position,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Colour => "Colour",
            Self::Opacity => "Opacity",
            Self::Weight => "Weight",
            Self::Edge => "Edge",
            Self::EdgeColour => "Edge colour",
            Self::Back => "Background",
            Self::Position => "Position",
        }
    }

    /// What there is to pick for it, by name, in the order it is gone through.
    pub fn names(self) -> Vec<&'static str> {
        fn of<T>(all: &[(T, &'static str)]) -> Vec<&'static str> {
            all.iter().map(|(_, name)| *name).collect()
        }
        match self {
            Self::Colour => of(&COLOURS),
            Self::Opacity => of(&OPACITIES),
            Self::Weight => of(&WEIGHTS),
            Self::Edge => of(&EDGES),
            Self::EdgeColour => of(&EDGE_COLOURS),
            Self::Back => of(&BACKS),
            Self::Position => of(&POSITIONS),
        }
    }

    /// Which of them `look` has.
    pub fn at(self, look: SubtitleLook) -> usize {
        fn at<T: Copy + PartialEq>(all: &[(T, &str)], of: T) -> usize {
            all.iter().position(|(one, _)| *one == of).unwrap_or(0)
        }
        match self {
            Self::Colour => at(&COLOURS, look.colour),
            Self::Opacity => at(&OPACITIES, look.opacity),
            Self::Weight => at(&WEIGHTS, look.weight),
            Self::Edge => at(&EDGES, look.edge),
            Self::EdgeColour => at(&EDGE_COLOURS, look.edge_colour),
            Self::Back => at(&BACKS, look.back),
            Self::Position => at(&POSITIONS, look.position),
        }
    }

    /// Gives `look` the one at `at` of them, or the last for a place there is none at.
    pub fn put(self, look: &mut SubtitleLook, at: usize) {
        fn one<T: Copy>(all: &[(T, &str)], at: usize) -> T {
            all[at.min(all.len() - 1)].0
        }
        match self {
            Self::Colour => look.colour = one(&COLOURS, at),
            Self::Opacity => look.opacity = one(&OPACITIES, at),
            Self::Weight => look.weight = one(&WEIGHTS, at),
            Self::Edge => look.edge = one(&EDGES, at),
            Self::EdgeColour => look.edge_colour = one(&EDGE_COLOURS, at),
            Self::Back => look.back = one(&BACKS, at),
            Self::Position => look.position = one(&POSITIONS, at),
        }
    }

    /// Whether it goes from least to most: such a one stops at its ends where it is set
    /// by going on and back, and the others go round.
    pub fn ends(self) -> bool {
        matches!(self, Self::Opacity | Self::Position)
    }

    /// How `look` has it.
    pub fn stands(self, look: SubtitleLook) -> &'static str {
        self.names()[self.at(look)]
    }

    /// The next of it in `look`, or the one before, and round.
    pub fn step(self, look: &mut SubtitleLook, forward: bool) {
        let (at, count) = (self.at(*look), self.names().len());
        let by = if forward { 1 } else { count - 1 };
        self.put(look, (at + by) % count);
    }
}

/// As it is kept: a word to each part, the three there were at first before the rest.
fn kept(look: SubtitleLook) -> String {
    let words = [
        name(&COLOURS, look.colour),
        name(&EDGES, look.edge),
        name(&BACKS, look.back),
        name(&WEIGHTS, look.weight),
        name(&OPACITIES, look.opacity),
        name(&POSITIONS, look.position),
        name(&EDGE_COLOURS, look.edge_colour),
    ];
    words.join(" ").to_lowercase()
}

/// What was kept, and for each word that cannot be read, or is not there because an
/// earlier version kept fewer, what nobody picked.
fn from_kept(text: &str) -> SubtitleLook {
    let mut words = text.split_whitespace();
    SubtitleLook {
        colour: called(&COLOURS, words.next()).unwrap_or_default(),
        edge: called(&EDGES, words.next()).unwrap_or_default(),
        back: called(&BACKS, words.next()).unwrap_or_default(),
        weight: called(&WEIGHTS, words.next()).unwrap_or_default(),
        opacity: called(&OPACITIES, words.next()).unwrap_or_default(),
        position: called(&POSITIONS, words.next()).unwrap_or_default(),
        edge_colour: called(&EDGE_COLOURS, words.next()).unwrap_or_default(),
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
            weight: SubtitleWeight::Bold,
            opacity: SubtitleOpacity::ThreeQuarters,
            position: SubtitlePosition::High,
            edge_colour: SubtitleEdgeColour::Blue,
        };
        cx.update(|cx| pick(yellow, cx));
        cx.run_until_parked();
        let kept = cx.foreground_executor().block_test(values.get(KEPT));
        let words = "yellow shadow dim bold 75% high blue";
        assert_eq!(kept, Ok(Some(words.to_owned())));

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
        assert_eq!(read.weight, SubtitleWeight::default(), "and is no weight");
        assert_eq!(from_kept(""), SubtitleLook::default());
        // Three words are what an earlier version kept: the rest is what nobody picked.
        let earlier = from_kept("yellow shadow dim");
        assert_eq!(earlier.colour, SubtitleColour::Yellow);
        assert_eq!(earlier.position, SubtitlePosition::Bottom);
        assert_eq!(earlier.opacity, SubtitleOpacity::Full);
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
