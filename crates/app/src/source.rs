//! What a program plugs into the player window.

use domain::{ItemId, PlayerCapabilities, QueueItem, Segment, Thumbnails};
use player::{LoadRequest, Track, TrackId, TrackKind, reporting::Report};
use std::{future::Future, pin::Pin, rc::Rc, time::Duration};

/// Something a source is still working on. It ends on the UI thread, so it may hold things that
/// cannot leave it.
pub type Pending<T> = Pin<Box<dyn Future<Output = Result<T, String>>>>;

/// What to play: one thing, or several to play one after the other.
pub struct Opened {
    /// In the order they are played. The window is called after the title of the one playing.
    pub items: Vec<QueueItem>,
    /// Which of them to start with.
    pub start: usize,
}

/// How to play one item.
pub struct Located {
    pub request: LoadRequest,
    /// A few words for the window about how it is delivered, if there is anything to say.
    pub note: Option<String>,
    /// Small pictures of moments of it, where the source has them.
    pub previews: Option<Previews>,
    /// Its intro, its credits and the like, where the source knows of them, in the order
    /// they come.
    pub segments: Vec<Segment>,
}

/// Small pictures of moments of what plays, for the seek bar to show the one under the
/// pointer.
#[derive(Clone)]
pub struct Previews {
    pub thumbnails: Thumbnails,
    /// Fetches one sheet of them, counted from 0: a JPEG, as it is encoded.
    pub sheet: Rc<dyn Fn(u32) -> Pending<Vec<u8>>>,
}

/// What a number that a source counts the tracks of an item by is to the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Numbered {
    /// One of the player's tracks.
    Track(TrackId),
    /// One of [`Source::audio`], by its place there.
    Audio(usize),
    /// One of [`Source::drawn`], by its place there.
    Drawn(usize),
}

/// Subtitles a source can draw into the picture of what it plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Drawn {
    pub name: String,
    /// What tells them from others by that name, said small beside it.
    pub detail: Option<String>,
    /// The language they say they are in: what is looked for in what plays next.
    pub language: Option<String>,
    /// They are in the picture now.
    pub on: bool,
}

/// One of the ways a source can deliver what it plays, for the user to pick among.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quality {
    pub name: String,
    /// What tells it from another by that name, said small beside it.
    pub detail: Option<String>,
    /// The one in use.
    pub on: bool,
}

/// Where the things a program plays come from. Blit's is a file or an address; Blitfin's is a
/// Jellyfin server.
///
/// The window owns the player and the playback session and asks the source for the rest. A
/// problem is given as words for the user.
pub trait Source {
    /// What the window says while [`Source::open`] is pending.
    fn waiting(&self) -> String {
        "opening".to_owned()
    }

    /// Finds what to play first. Called once, when the window opens.
    fn open(&mut self) -> Pending<Opened>;

    /// Says how to play an item the playback session asks for, given what the player can take.
    fn locate(&mut self, item: &ItemId, capabilities: &PlayerCapabilities) -> Pending<Located>;

    /// The qualities the source can deliver in, best first. Empty, as by default, when there
    /// is nothing to choose.
    fn qualities(&self) -> Vec<Quality> {
        Vec::new()
    }

    /// The user picked the one at `index` of [`Source::qualities`]. Whatever is located from
    /// now on comes in it; the window has what is playing located again right away.
    fn set_quality(&mut self, _index: usize) {}

    /// The audio `item` can be had with, where that is the source's to choose and not the
    /// player's: what plays has one audio track in it, as a conversion has, and another
    /// means asking for it anew. Fewer than two, as by default, is no choice.
    fn audio(&self, _item: &ItemId) -> Vec<Quality> {
        Vec::new()
    }

    /// The user picked the one at `index` of [`Source::audio`] for `item`. The window has it
    /// located again right away.
    fn set_audio(&mut self, _item: &ItemId, _index: usize) {}

    /// The subtitles `item` can be had with that are no track of the player's: the source
    /// draws them into the picture, as a server does that converts a video whose subtitles
    /// are pictures themselves. They are listed after the player's own.
    fn drawn(&self, _item: &ItemId) -> Vec<Drawn> {
        Vec::new()
    }

    /// The user picked the one at `index` of [`Source::drawn`] for `item`. The window has it
    /// located again right away. While one of them is on, [`Source::picked`] with subtitles
    /// says that it no longer is to be, and the window has the item located again as well.
    fn set_drawn(&mut self, _item: &ItemId, _index: usize) {}

    /// Whether the stretches of [`Located::segments`] are skipped as they begin, without
    /// anybody asking: asked each time one begins, so a change holds at once.
    fn skips_unasked(&self) -> bool {
        false
    }

    /// Whether surround sound is to be handed to the audio device undecoded where that can
    /// be, as was last chosen, for a source that keeps such choices.
    fn passthrough(&self) -> bool {
        false
    }

    /// The user chose that anew.
    fn set_passthrough(&mut self, _on: bool) {}

    /// Whether what follows plays by itself when something ends. Where not, that stays at
    /// its end, and what follows is offered and no more.
    fn goes_on(&self) -> bool {
        true
    }

    /// How far a step back or forward goes, for a source that keeps such a choice.
    fn step(&self) -> Option<Duration> {
        None
    }

    /// What `number` is, where the source has numbers of its own for the tracks of `item`,
    /// as a server has for the streams of a file: for whoever asks for a track by one, as
    /// another client does. `None` for a number it does not know.
    fn numbered(&self, _item: &ItemId, _kind: TrackKind, _number: i32) -> Option<Numbered> {
        None
    }

    /// Something about the playback of `item` is due to be told to whoever keeps track of it
    /// (see `player::reporting`). Nobody waits for it.
    fn report(&mut self, _item: &ItemId, _report: Report) {}

    /// Somebody asked for another track of `kind` while `item` plays, from here or from
    /// elsewhere: `track`, or none of that kind. Not what the player starts with by itself.
    /// For a source that keeps such choices.
    fn picked(&mut self, _item: &ItemId, _kind: TrackKind, _track: Option<&Track>) {}

    /// Playback is over for good. May block for a moment so that what was reported last can
    /// still arrive.
    fn finish(&mut self) {}

    /// For the output of a scripted check: whatever of the source's state is worth a look.
    fn summary(&self) -> String {
        String::new()
    }
}
