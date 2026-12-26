//! When to tell a server what is playing (plan §5.5 and §6.3): once when an item starts, about
//! every ten seconds while it plays, at once when it is paused or resumed or another track is
//! chosen, and once when it ends, with the place it ended at.
//!
//! This works from the session's state alone, so it is the same for every kind of media and
//! every server. It does no I/O and reads no clock: whoever drives the session calls
//! [`ReportSchedule::update`] after each change and sends what comes back.

use crate::{PlaybackState, Status, TrackId, TrackKind};
use domain::QueueId;
use std::time::Duration;
use web_time::Instant;

/// While an item plays, progress is reported this often.
pub const PROGRESS_INTERVAL: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReportKind {
    Started,
    Progress,
    Stopped,
}

/// One thing to tell the server.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    pub kind: ReportKind,
    pub item: QueueId,
    /// For [`ReportKind::Stopped`], the last position the item was seen at.
    pub position: Duration,
    pub paused: bool,
    /// The audio track that is on, once the player has said what it plays.
    pub audio: Option<TrackId>,
    /// The subtitle track that is on. `None` is none.
    pub subtitles: Option<TrackId>,
}

struct Playing {
    item: QueueId,
    position: Duration,
    paused: bool,
    /// The audio and the subtitle track that were on.
    tracks: (Option<TrackId>, Option<TrackId>),
    reported_at: Instant,
}

/// The audio and the subtitle track that are on.
fn chosen(state: &PlaybackState) -> (Option<TrackId>, Option<TrackId>) {
    let on = |kind| {
        let is_on = |track: &&crate::Track| track.kind == kind && track.selected;
        state.tracks.iter().find(is_on).map(|track| track.id)
    };
    (on(TrackKind::Audio), on(TrackKind::Subtitle))
}

/// Remembers what was last reported and works out what is due.
#[derive(Default)]
pub struct ReportSchedule {
    playing: Option<Playing>,
}

impl ReportSchedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// What has to be reported now, in order. Call whenever the session's state may have
    /// changed; calling more often than needed costs nothing.
    pub fn update(&mut self, state: &PlaybackState, now: Instant) -> Vec<Report> {
        // Only an item the player has loaded counts as playing.
        let current = state.current.filter(|_| state.status == Status::Loaded);
        let mut due = Vec::new();
        if self
            .playing
            .as_ref()
            .is_some_and(|playing| Some(playing.item) != current)
        {
            due.extend(self.finish());
        }
        let Some(item) = current else { return due };
        let (position, paused, tracks) = (state.position, state.paused, chosen(state));
        let kind = match &mut self.playing {
            None => {
                self.playing = Some(Playing {
                    item,
                    position,
                    paused,
                    tracks,
                    reported_at: now,
                });
                Some(ReportKind::Started)
            }
            Some(playing) => {
                // A server keeps the tracks only from a report of progress, so a choice is
                // not left for the next one that is due.
                let changed = playing.paused != paused || playing.tracks != tracks;
                let interval_over =
                    now.saturating_duration_since(playing.reported_at) >= PROGRESS_INTERVAL;
                (playing.position, playing.paused, playing.tracks) = (position, paused, tracks);
                (changed || interval_over).then(|| {
                    playing.reported_at = now;
                    ReportKind::Progress
                })
            }
        };
        due.extend(kind.map(|kind| Report {
            kind,
            item,
            position,
            paused,
            audio: tracks.0,
            subtitles: tracks.1,
        }));
        due
    }

    /// The report that ends what is playing, if anything is. For when playback is shut down
    /// without the session getting to say so, as when the app quits.
    pub fn finish(&mut self) -> Option<Report> {
        let playing = self.playing.take()?;
        Some(Report {
            kind: ReportKind::Stopped,
            item: playing.item,
            position: playing.position,
            paused: playing.paused,
            audio: playing.tracks.0,
            subtitles: playing.tracks.1,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ReportKind::{Progress, Started, Stopped};

    fn secs(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    struct Run {
        schedule: ReportSchedule,
        state: PlaybackState,
        start: Instant,
    }

    impl Run {
        /// Item `item` loaded and playing from the beginning.
        fn playing(item: QueueId) -> Self {
            let state = PlaybackState {
                status: Status::Loaded,
                current: Some(item),
                ..PlaybackState::default()
            };
            Self {
                schedule: ReportSchedule::new(),
                state,
                start: Instant::now(),
            }
        }

        /// What is due `at` seconds into the run, with playback at `position`.
        fn at(&mut self, at: u64, position: u64) -> Vec<Report> {
            self.state.position = secs(position);
            self.schedule.update(&self.state, self.start + secs(at))
        }

        /// The kinds reported over `seconds`, asked four times a second as a player's position
        /// reports would, with the position keeping up with the clock.
        fn play_for(&mut self, from: u64, seconds: u64) -> Vec<(u64, ReportKind)> {
            let mut reported = Vec::new();
            for quarter in from * 4..=(from + seconds) * 4 {
                self.state.position = Duration::from_millis(quarter * 250);
                let now = self.start + Duration::from_millis(quarter * 250);
                reported.extend(
                    self.schedule
                        .update(&self.state, now)
                        .iter()
                        .map(|report| (quarter / 4, report.kind)),
                );
            }
            reported
        }
    }

    #[test]
    fn nothing_is_reported_until_an_item_is_loaded() {
        let item = QueueId::fresh();
        let mut schedule = ReportSchedule::new();
        let now = Instant::now();
        let mut state = PlaybackState::default();
        assert_eq!(schedule.update(&state, now), []);
        state.current = Some(item);
        state.status = Status::Loading;
        assert_eq!(schedule.update(&state, now), []);
        state.status = Status::Loaded;
        assert_eq!(
            schedule.update(&state, now),
            [Report {
                kind: Started,
                item,
                position: Duration::ZERO,
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );
        assert_eq!(schedule.update(&state, now), [], "only once");
    }

    #[test]
    fn progress_comes_every_ten_seconds_while_playing() {
        let mut run = Run::playing(QueueId::fresh());
        assert_eq!(
            run.play_for(0, 35),
            [(0, Started), (10, Progress), (20, Progress), (30, Progress)]
        );
    }

    #[test]
    fn a_choice_of_track_is_reported_at_once_and_stays_in_what_follows() {
        let item = QueueId::fresh();
        let mut run = Run::playing(item);
        let track = |kind, id, selected| crate::Track {
            id: TrackId(id),
            kind,
            title: None,
            language: None,
            codec: None,
            notes: Default::default(),
            selected,
        };
        run.state.tracks = vec![
            track(TrackKind::Audio, 1, true),
            track(TrackKind::Audio, 2, false),
            track(TrackKind::Subtitle, 1, false),
        ];
        let said = |reports: Vec<Report>| -> Vec<_> {
            let said = |report: &Report| (report.kind, report.audio, report.subtitles);
            reports.iter().map(said).collect()
        };
        assert_eq!(said(run.at(0, 0)), [(Started, Some(TrackId(1)), None)]);
        assert_eq!(run.at(1, 1), []);

        run.state.tracks[2].selected = true;
        assert_eq!(
            said(run.at(2, 2)),
            [(Progress, Some(TrackId(1)), Some(TrackId(1)))]
        );
        assert_eq!(run.at(3, 3), [], "only once");
        (run.state.tracks[0].selected, run.state.tracks[1].selected) = (false, true);
        assert_eq!(
            said(run.at(4, 4)),
            [(Progress, Some(TrackId(2)), Some(TrackId(1)))]
        );

        // The end says them too.
        run.state.status = Status::Idle;
        assert_eq!(
            said(run.at(5, 5)),
            [(Stopped, Some(TrackId(2)), Some(TrackId(1)))]
        );
    }

    #[test]
    fn pausing_and_resuming_are_reported_at_once_and_restart_the_interval() {
        let item = QueueId::fresh();
        let mut run = Run::playing(item);
        run.at(0, 0);

        run.state.paused = true;
        assert_eq!(
            run.at(4, 4),
            [Report {
                kind: Progress,
                item,
                position: secs(4),
                paused: true,
                audio: None,
                subtitles: None,
            }]
        );
        assert_eq!(run.at(5, 4), []);
        run.state.paused = false;
        assert_eq!(
            run.at(6, 4),
            [Report {
                kind: Progress,
                item,
                position: secs(4),
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );

        // Ten seconds from the last report, not from the start.
        assert_eq!(run.at(15, 13), []);
        assert_eq!(
            run.at(16, 14),
            [Report {
                kind: Progress,
                item,
                position: secs(14),
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );
    }

    #[test]
    fn an_item_that_gives_way_to_another_is_ended_where_it_was_last_seen() {
        let (first, second) = (QueueId::fresh(), QueueId::fresh());
        let mut run = Run::playing(first);
        run.at(0, 0);
        run.at(7, 7);

        // The session moves on: the next item is current and loading, and its position is 0.
        run.state.current = Some(second);
        run.state.status = Status::Loading;
        assert_eq!(
            run.at(8, 0),
            [Report {
                kind: Stopped,
                item: first,
                position: secs(7),
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );
        assert_eq!(run.at(8, 0), []);

        run.state.status = Status::Loaded;
        assert_eq!(
            run.at(9, 0),
            [Report {
                kind: Started,
                item: second,
                position: Duration::ZERO,
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );
    }

    #[test]
    fn a_change_seen_in_one_step_ends_the_old_item_before_starting_the_new() {
        let (first, second) = (QueueId::fresh(), QueueId::fresh());
        let mut run = Run::playing(first);
        run.at(0, 0);
        run.at(3, 3);
        run.state.current = Some(second);
        let kinds: Vec<_> = run
            .at(4, 0)
            .iter()
            .map(|report| (report.kind, report.item, report.position))
            .collect();
        assert_eq!(
            kinds,
            [(Stopped, first, secs(3)), (Started, second, Duration::ZERO)]
        );
    }

    #[test]
    fn stopping_ends_the_item_and_so_does_shutting_down() {
        let item = QueueId::fresh();
        let mut run = Run::playing(item);
        run.at(0, 0);
        run.at(5, 5);
        run.state.status = Status::Idle;
        assert_eq!(
            run.at(6, 5),
            [Report {
                kind: Stopped,
                item,
                position: secs(5),
                paused: false,
                audio: None,
                subtitles: None,
            }]
        );
        assert_eq!(run.schedule.finish(), None, "already ended");

        let mut run = Run::playing(item);
        run.at(0, 0);
        run.at(2, 2);
        assert_eq!(
            run.schedule.finish(),
            Some(Report {
                kind: Stopped,
                item,
                position: secs(2),
                paused: false,
                audio: None,
                subtitles: None,
            })
        );
        assert_eq!(run.schedule.finish(), None);
    }
}
