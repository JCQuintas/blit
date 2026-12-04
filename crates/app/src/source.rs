//! What a program plugs into the player window.

use domain::{ItemId, PlayerCapabilities, QueueItem};
use player::{LoadRequest, reporting::Report};
use std::{future::Future, pin::Pin};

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

    /// Something about the playback of `item` is due to be told to whoever keeps track of it
    /// (see `player::reporting`). Nobody waits for it.
    fn report(&mut self, _item: &ItemId, _report: Report) {}

    /// Playback is over for good. May block for a moment so that what was reported last can
    /// still arrive.
    fn finish(&mut self) {}

    /// For the output of a scripted check: whatever of the source's state is worth a look.
    fn summary(&self) -> String {
        String::new()
    }
}
