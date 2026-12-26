//! How loud things play: picked in the player, the same for whatever plays next, and
//! kept between runs where a program says where (docs/decisions/0062).

use futures::{StreamExt as _, channel::mpsc};
use gpui::{App, Global};
use platform::storage::KvStore;

/// Under what the volume is kept.
const KEPT: &str = "sound";

/// The volume, 0 to 1, and whether the sound is off all the same.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound {
    pub volume: f32,
    pub muted: bool,
}

impl Default for Sound {
    fn default() -> Self {
        Self {
            volume: 1.,
            muted: false,
        }
    }
}

impl Global for Sound {}

impl Sound {
    /// As it is kept: the volume in hundredths. Not whether the sound is off, which holds
    /// for what plays next and no longer: a program that starts silent looks broken.
    fn kept(self) -> String {
        format!("{}", (self.volume * 100.).round())
    }

    /// What was kept, and full volume where that says nothing that can be read.
    fn from_kept(text: &str) -> Self {
        let hundredths = text.trim().parse::<f32>().ok();
        let hundredths = hundredths.filter(|hundredths| hundredths.is_finite());
        Self {
            volume: hundredths.map_or(1., |hundredths| (hundredths / 100.).clamp(0., 1.)),
            muted: false,
        }
    }
}

/// What was picked, and full volume while nothing was. Full volume too where the device
/// sets how loud it is itself (`platform::own_volume`): the player has no line for it
/// there, and an iPhone takes no volume from a page at all (docs/decisions/0083).
pub fn picked(cx: &App) -> Sound {
    let sound = cx.try_global::<Sound>().copied().unwrap_or_default();
    if platform::own_volume() {
        Sound {
            volume: 1.,
            ..sound
        }
    } else {
        sound
    }
}

/// Takes `sound` for what plays from now on. Whoever watches hears of it only if it is
/// another than before, and what plays is drawn again to take it.
pub fn pick(sound: Sound, cx: &mut App) {
    if picked(cx) != sound {
        cx.set_global(sound);
        cx.refresh_windows();
    }
}

/// Takes the volume an earlier run kept in `values`, and keeps there whatever is picked
/// from then on. Out of the way: until it is read, things play at full volume.
pub fn keep(values: impl KvStore + 'static, cx: &mut App) {
    cx.spawn(async move |cx| {
        let mut kept = match values.get(KEPT).await {
            Ok(kept) => kept.unwrap_or_default(),
            Err(problem) => {
                log::warn!("how loud it was before could not be read: {problem}");
                String::new()
            }
        };
        if !kept.is_empty() {
            let sound = Sound::from_kept(&kept);
            cx.update(|cx| pick(sound, cx));
        }
        let (changed, mut changes) = mpsc::unbounded();
        cx.update(|cx| {
            cx.observe_global::<Sound>(move |cx| {
                changed.unbounded_send(picked(cx)).ok();
            })
            .detach();
        });
        // One after the other, and of those that wait only the last: a drag along the
        // volume's line picks many in a moment.
        while let Some(mut sound) = changes.next().await {
            while let Ok(later) = changes.try_recv() {
                sound = later;
            }
            if sound.kept() == kept {
                continue;
            }
            kept = sound.kept();
            if let Err(problem) = values.set(KEPT, &kept).await {
                log::warn!("how loud it is was not kept: {problem}");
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
    fn the_volume_picked_is_kept_and_the_next_run_takes_it(cx: &mut TestAppContext) {
        let values = Rc::new(MemoryStore::new());
        cx.update(|cx| keep(values.clone(), cx));
        cx.run_until_parked();
        // Nothing was kept: full volume, and nothing is written for that.
        assert_eq!(cx.update(|cx| picked(cx)), Sound::default());

        // Many in a moment, as a drag picks them, and the sound off at the end.
        for hundredths in [80, 60, 40] {
            let volume = hundredths as f32 / 100.;
            let muted = hundredths == 40;
            cx.update(|cx| pick(Sound { volume, muted }, cx));
        }
        cx.run_until_parked();
        let kept = cx.foreground_executor().block_test(values.get(KEPT));
        assert_eq!(kept, Ok(Some("40".to_owned())));

        // Another run, with the same things kept.
        let next = TestAppContext::single();
        next.update(|cx| keep(values.clone(), cx));
        next.run_until_parked();
        let quiet = Sound {
            volume: 0.4,
            muted: false,
        };
        assert_eq!(next.update(|cx| picked(cx)), quiet);
    }

    #[test]
    fn what_is_kept_is_read_back_and_anything_else_is_full_volume() {
        let quiet = Sound {
            volume: 0.35,
            muted: true,
        };
        assert_eq!(quiet.kept(), "35");
        // Whether the sound was off is not kept.
        assert_eq!(Sound::from_kept(&quiet.kept()).volume, 0.35);
        assert!(!Sound::from_kept(&quiet.kept()).muted);
        for nothing in ["", "loud", "NaN", "inf"] {
            assert_eq!(Sound::from_kept(nothing), Sound::default(), "{nothing:?}");
        }
        assert_eq!(Sound::from_kept("250").volume, 1.);
        assert_eq!(Sound::from_kept("-3").volume, 0.);
    }
}
