//! The play queue: the source of truth for what plays next (PLAN.md §5.1). It knows nothing
//! about media kinds or players.

use domain::{QueueId, QueueItem};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RepeatMode {
    #[default]
    Off,
    One,
    All,
}

/// Why the queue is moving on. Repeat-one only holds an item that finished by itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance {
    /// The current item played to its end.
    Auto,
    /// Someone asked for the next item.
    User,
}

#[derive(Clone, Debug, Default)]
pub struct Queue {
    /// Items in play order.
    items: Vec<QueueItem>,
    /// The order before shuffling. Present only while shuffled.
    unshuffled: Option<Vec<QueueId>>,
    /// Index into `items`.
    current: Option<usize>,
    repeat: RepeatMode,
}

impl Queue {
    pub fn new() -> Self {
        Self::default()
    }

    /// Items in play order.
    pub fn items(&self) -> &[QueueItem] {
        &self.items
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn current(&self) -> Option<&QueueItem> {
        self.current.and_then(|index| self.items.get(index))
    }

    pub fn repeat(&self) -> RepeatMode {
        self.repeat
    }

    pub fn set_repeat(&mut self, mode: RepeatMode) {
        self.repeat = mode;
    }

    pub fn is_shuffled(&self) -> bool {
        self.unshuffled.is_some()
    }

    /// Replaces everything and makes `start` the current item. Clears shuffle.
    pub fn replace(&mut self, items: Vec<QueueItem>, start: usize) {
        self.current = items.len().checked_sub(1).map(|last| start.min(last));
        self.items = items;
        self.unshuffled = None;
    }

    /// Makes `items` everything there is, in their order, the current item still current.
    /// Changes nothing, and says so, where the current item is not among them. Clears
    /// shuffle: the order is whoever's it was that gave it.
    pub fn relist(&mut self, items: Vec<QueueItem>) -> bool {
        let current = self.current().map(|item| item.queue_id);
        let at = items.iter().position(|item| Some(item.queue_id) == current);
        if at.is_none() {
            return false;
        }
        (self.items, self.current, self.unshuffled) = (items, at, None);
        true
    }

    /// Adds an item at the end.
    pub fn append(&mut self, item: QueueItem) {
        if let Some(order) = &mut self.unshuffled {
            order.push(item.queue_id);
        }
        self.items.push(item);
    }

    /// Adds an item right after the current one (first, if nothing is current).
    pub fn insert_next(&mut self, item: QueueItem) {
        let current = self.current().map(|current| current.queue_id);
        if let Some(order) = &mut self.unshuffled {
            let after = current.and_then(|id| order.iter().position(|other| *other == id));
            order.insert(after.map_or(0, |index| index + 1), item.queue_id);
        }
        self.items
            .insert(self.current.map_or(0, |index| index + 1), item);
    }

    /// Removes an item. If it was the current one, the item that followed becomes current, or
    /// nothing if it was the last.
    pub fn remove(&mut self, id: QueueId) -> Option<QueueItem> {
        let index = self.index_of(id)?;
        if let Some(order) = &mut self.unshuffled {
            order.retain(|other| *other != id);
        }
        let item = self.items.remove(index);
        self.current = match self.current {
            Some(current) if index < current => Some(current - 1),
            Some(current) if index == current => (current < self.items.len()).then_some(current),
            other => other,
        };
        Some(item)
    }

    /// Moves an item to position `to` in play order. The current item stays current.
    pub fn move_item(&mut self, id: QueueId, to: usize) -> bool {
        let Some(from) = self.index_of(id) else {
            return false;
        };
        let current = self.current().map(|item| item.queue_id);
        let item = self.items.remove(from);
        self.items.insert(to.min(self.items.len()), item);
        self.current = current.and_then(|id| self.index_of(id));
        true
    }

    /// Shuffles the play order. The current item moves to the front and keeps playing; the
    /// original order is remembered for [`Queue::unshuffle`]. The same seed gives the same order.
    pub fn shuffle(&mut self, seed: u64) {
        if self.is_shuffled() {
            return;
        }
        self.unshuffled = Some(self.items.iter().map(|item| item.queue_id).collect());
        let first = match self.current {
            Some(current) => {
                self.items.swap(0, current);
                self.current = Some(0);
                1
            }
            None => 0,
        };
        // Fisher-Yates driven by xorshift64, which must not start at zero.
        let mut state = seed | 1;
        for upper in (first + 1..self.items.len()).rev() {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            let pick = first + (state % (upper - first + 1) as u64) as usize;
            self.items.swap(upper, pick);
        }
    }

    /// Restores the order from before [`Queue::shuffle`], including items added since.
    pub fn unshuffle(&mut self) {
        let Some(order) = self.unshuffled.take() else {
            return;
        };
        let current = self.current().map(|item| item.queue_id);
        let rank: HashMap<QueueId, usize> = order
            .into_iter()
            .enumerate()
            .map(|(index, id)| (id, index))
            .collect();
        self.items
            .sort_by_key(|item| rank.get(&item.queue_id).copied().unwrap_or(usize::MAX));
        self.current = current.and_then(|id| self.index_of(id));
    }

    /// The item [`Queue::advance`] would move to.
    pub fn peek_next(&self, reason: Advance) -> Option<&QueueItem> {
        self.next_index(reason)
            .and_then(|index| self.items.get(index))
    }

    /// Moves to the next item and returns it, or returns `None` and stays put at the end.
    pub fn advance(&mut self, reason: Advance) -> Option<&QueueItem> {
        let next = self.next_index(reason)?;
        self.current = Some(next);
        self.current()
    }

    /// Moves to the previous item. At the first item it stays there (or wraps with repeat-all).
    pub fn previous(&mut self) -> Option<&QueueItem> {
        let current = self.current?;
        self.current = Some(match current.checked_sub(1) {
            Some(previous) => previous,
            None if self.repeat == RepeatMode::All => self.items.len() - 1,
            None => 0,
        });
        self.current()
    }

    pub fn jump_to(&mut self, id: QueueId) -> Option<&QueueItem> {
        self.current = Some(self.index_of(id)?);
        self.current()
    }

    fn index_of(&self, id: QueueId) -> Option<usize> {
        self.items.iter().position(|item| item.queue_id == id)
    }

    fn next_index(&self, reason: Advance) -> Option<usize> {
        let current = self.current?;
        match (self.repeat, reason) {
            (RepeatMode::One, Advance::Auto) => Some(current),
            (RepeatMode::All, _) => Some((current + 1) % self.items.len()),
            _ => (current + 1 < self.items.len()).then_some(current + 1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::MediaKind;

    fn queue(count: usize) -> (Queue, Vec<QueueId>) {
        let items: Vec<QueueItem> = (0..count)
            .map(|n| {
                QueueItem::new(
                    format!("item-{n}").as_str(),
                    MediaKind::Audio,
                    format!("Track {n}"),
                )
            })
            .collect();
        let ids = items.iter().map(|item| item.queue_id).collect();
        let mut queue = Queue::new();
        queue.replace(items, 0);
        (queue, ids)
    }

    fn order(queue: &Queue) -> Vec<QueueId> {
        queue.items().iter().map(|item| item.queue_id).collect()
    }

    fn current(queue: &Queue) -> Option<QueueId> {
        queue.current().map(|item| item.queue_id)
    }

    #[test]
    fn replace_clamps_start_and_handles_empty() {
        let (mut queue, ids) = queue(3);
        assert_eq!(current(&queue), Some(ids[0]));
        let items = queue.items().to_vec();
        queue.replace(items, 99);
        assert_eq!(current(&queue), Some(ids[2]));
        queue.replace(Vec::new(), 0);
        assert_eq!(current(&queue), None);
        assert!(queue.advance(Advance::User).is_none());
        assert!(queue.previous().is_none());
    }

    #[test]
    fn advance_stops_at_the_end_without_repeat() {
        let (mut queue, ids) = queue(2);
        assert_eq!(
            queue.advance(Advance::Auto).map(|item| item.queue_id),
            Some(ids[1])
        );
        assert!(queue.advance(Advance::Auto).is_none());
        assert_eq!(current(&queue), Some(ids[1]), "stays on the last item");
    }

    #[test]
    fn repeat_all_wraps_both_ways() {
        let (mut queue, ids) = queue(3);
        queue.set_repeat(RepeatMode::All);
        assert_eq!(queue.previous().map(|item| item.queue_id), Some(ids[2]));
        assert_eq!(
            queue.advance(Advance::Auto).map(|item| item.queue_id),
            Some(ids[0])
        );
    }

    #[test]
    fn repeat_one_holds_only_an_item_that_finished_by_itself() {
        let (mut queue, ids) = queue(3);
        queue.set_repeat(RepeatMode::One);
        assert_eq!(
            queue.peek_next(Advance::Auto).map(|item| item.queue_id),
            Some(ids[0])
        );
        assert_eq!(
            queue.advance(Advance::Auto).map(|item| item.queue_id),
            Some(ids[0])
        );
        assert_eq!(
            queue.advance(Advance::User).map(|item| item.queue_id),
            Some(ids[1])
        );
    }

    #[test]
    fn previous_at_the_first_item_stays_there() {
        let (mut queue, ids) = queue(2);
        assert_eq!(queue.previous().map(|item| item.queue_id), Some(ids[0]));
    }

    #[test]
    fn insert_next_and_append() {
        let (mut queue, ids) = queue(2);
        let next = QueueItem::new("next", MediaKind::Audio, "Next");
        let last = QueueItem::new("last", MediaKind::Audio, "Last");
        let (next_id, last_id) = (next.queue_id, last.queue_id);
        queue.append(last);
        queue.insert_next(next);
        assert_eq!(order(&queue), [ids[0], next_id, ids[1], last_id]);
        assert_eq!(current(&queue), Some(ids[0]));
    }

    #[test]
    fn the_same_item_can_be_queued_twice() {
        let (mut queue, _) = queue(1);
        let again = QueueItem::new("item-0", MediaKind::Audio, "Track 0");
        assert_eq!(again.item_id, queue.items()[0].item_id);
        assert_ne!(again.queue_id, queue.items()[0].queue_id);
        queue.append(again);
        assert_eq!(queue.len(), 2);
    }

    #[test]
    fn remove_keeps_the_current_item_current() {
        let (mut queue, ids) = queue(4);
        queue.jump_to(ids[2]);
        queue.remove(ids[0]);
        assert_eq!(current(&queue), Some(ids[2]), "removing an earlier item");
        queue.remove(ids[2]);
        assert_eq!(
            current(&queue),
            Some(ids[3]),
            "removing the current item moves to the one after it"
        );
        queue.remove(ids[3]);
        assert_eq!(
            current(&queue),
            None,
            "removing the current, last item leaves nothing current"
        );
        assert_eq!(order(&queue), [ids[1]]);
        assert!(queue.remove(ids[3]).is_none(), "already gone");
    }

    #[test]
    fn relisting_keeps_what_is_current_and_takes_the_order_given() {
        let (mut queue, ids) = queue(3);
        queue.jump_to(ids[1]);
        queue.shuffle(7);
        let added = QueueItem::new("item-9", MediaKind::Audio, "Track 9");
        let new = added.queue_id;
        // Another order, one more, one gone: the current one is where it was put.
        let items = queue.items().to_vec();
        let of = |id: QueueId| items.iter().find(|item| item.queue_id == id).unwrap();
        let listed = vec![added, of(ids[2]).clone(), of(ids[1]).clone()];
        assert!(queue.relist(listed));
        assert_eq!(order(&queue), [new, ids[2], ids[1]]);
        assert_eq!(current(&queue), Some(ids[1]));
        assert!(!queue.is_shuffled());
        // Without the current one among them nothing changes.
        assert!(!queue.relist(vec![of(ids[0]).clone()]));
        assert_eq!(order(&queue), [new, ids[2], ids[1]]);
    }

    #[test]
    fn move_item_keeps_the_current_item_current() {
        let (mut queue, ids) = queue(4);
        queue.jump_to(ids[1]);
        assert!(queue.move_item(ids[1], 3));
        assert_eq!(order(&queue), [ids[0], ids[2], ids[3], ids[1]]);
        assert_eq!(current(&queue), Some(ids[1]));
        assert!(queue.move_item(ids[0], 99), "clamped to the end");
        assert_eq!(order(&queue), [ids[2], ids[3], ids[1], ids[0]]);
        assert_eq!(current(&queue), Some(ids[1]));
    }

    #[test]
    fn shuffle_keeps_the_current_item_first_and_is_reversible() {
        let (mut queue, ids) = queue(20);
        queue.jump_to(ids[7]);
        queue.shuffle(42);
        assert!(queue.is_shuffled());
        assert_eq!(current(&queue), Some(ids[7]));
        assert_eq!(order(&queue)[0], ids[7]);
        assert_ne!(order(&queue), ids, "20 items are not left in order");
        let mut sorted = order(&queue);
        sorted.sort_by_key(|id| ids.iter().position(|other| other == id));
        assert_eq!(
            sorted, ids,
            "a permutation: nothing lost, nothing duplicated"
        );

        queue.unshuffle();
        assert!(!queue.is_shuffled());
        assert_eq!(order(&queue), ids);
        assert_eq!(current(&queue), Some(ids[7]));
    }

    #[test]
    fn shuffle_is_deterministic_per_seed() {
        let (mut first, _) = queue(20);
        let mut second = first.clone();
        let mut third = first.clone();
        first.shuffle(7);
        second.shuffle(7);
        third.shuffle(8);
        assert_eq!(order(&first), order(&second));
        assert_ne!(order(&first), order(&third));
    }

    #[test]
    fn items_added_while_shuffled_survive_unshuffle() {
        let (mut queue, ids) = queue(4);
        queue.jump_to(ids[2]);
        queue.shuffle(1);
        let next = QueueItem::new("next", MediaKind::Audio, "Next");
        let last = QueueItem::new("last", MediaKind::Audio, "Last");
        let (next_id, last_id) = (next.queue_id, last.queue_id);
        queue.insert_next(next);
        queue.append(last);
        assert_eq!(
            order(&queue)[1],
            next_id,
            "plays right after the current item"
        );
        queue.remove(ids[0]);

        queue.unshuffle();
        assert_eq!(order(&queue), [ids[1], ids[2], next_id, ids[3], last_id]);
        assert_eq!(current(&queue), Some(ids[2]));
    }
}
