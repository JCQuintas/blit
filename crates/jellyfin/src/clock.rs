//! Estimating the server's clock, the way NTP does, so that "at this server time" can be turned
//! into a local instant. SyncPlay schedules playback that way.
//!
//! Nothing here keeps time by itself: the app takes a [`ClockSample`] now and then (a few at
//! start, then one a minute is plenty) and hands it to [`ServerClock::record`].

use crate::{Error, Jellyfin, Result};
use chrono::{DateTime, TimeDelta, Utc};
use std::{collections::VecDeque, time::Duration};
use web_time::Instant;

/// UTC as the server's clock tells it.
pub type ServerTime = DateTime<Utc>;

/// One exchange with the server's time endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClockSample {
    /// When the request left, on the local clock.
    pub sent: Instant,
    /// When the answer arrived, on the local clock.
    pub received: Instant,
    /// When the server got the request, on its clock.
    pub server_received: ServerTime,
    /// When the server sent the answer, on its clock.
    pub server_sent: ServerTime,
}

impl ClockSample {
    /// Time spent on the network: the whole exchange minus the server's share of it.
    pub fn round_trip(&self) -> Duration {
        let total = self.received.saturating_duration_since(self.sent);
        let server = (self.server_sent - self.server_received)
            .to_std()
            .unwrap_or_default();
        total.saturating_sub(server)
    }

    /// The two moments this sample says are the same one: the middle of the exchange on each
    /// clock. That is exact when both directions took equally long, and off by at most half the
    /// round trip when they did not.
    fn anchor(&self) -> (Instant, ServerTime) {
        let local = self.sent + self.received.saturating_duration_since(self.sent) / 2;
        let server = self.server_received + (self.server_sent - self.server_received) / 2;
        (local, server)
    }
}

/// Converts between server time and local instants.
///
/// Keeps the last few samples and trusts the one with the shortest round trip, since its error
/// bound is the smallest. Older samples fall out, so a drifting clock is followed.
#[derive(Clone, Debug, Default)]
pub struct ServerClock {
    samples: VecDeque<ClockSample>,
}

impl ServerClock {
    const SAMPLES_KEPT: usize = 8;

    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, sample: ClockSample) {
        if self.samples.len() == Self::SAMPLES_KEPT {
            self.samples.pop_front();
        }
        self.samples.push_back(sample);
    }

    fn best(&self) -> Option<&ClockSample> {
        self.samples.iter().min_by_key(|sample| sample.round_trip())
    }

    /// Network time of the sample in use: twice the worst-case error. `None` before the first
    /// sample.
    pub fn round_trip(&self) -> Option<Duration> {
        self.best().map(ClockSample::round_trip)
    }

    /// What the server's clock shows at a local instant. `None` before the first sample.
    pub fn to_server(&self, local: Instant) -> Option<ServerTime> {
        let (anchor_local, anchor_server) = self.best()?.anchor();
        if local >= anchor_local {
            anchor_server.checked_add_signed(TimeDelta::from_std(local - anchor_local).ok()?)
        } else {
            anchor_server.checked_sub_signed(TimeDelta::from_std(anchor_local - local).ok()?)
        }
    }

    /// The local instant at which the server's clock shows `server`. `None` before the first
    /// sample, or when that instant cannot be represented.
    pub fn to_local(&self, server: ServerTime) -> Option<Instant> {
        let (anchor_local, anchor_server) = self.best()?.anchor();
        let ahead = server - anchor_server;
        match ahead.to_std() {
            Ok(ahead) => anchor_local.checked_add(ahead),
            Err(_) => anchor_local.checked_sub((-ahead).to_std().ok()?),
        }
    }
}

impl Jellyfin {
    /// Asks the server what time it is. Needs no sign-in.
    pub async fn clock_sample(&self) -> Result<ClockSample> {
        let sent = Instant::now();
        let answer = self.api.get_utc_time().send().await?.into_inner();
        let received = Instant::now();
        let missing = || Error::invalid("time answer without a time");
        Ok(ClockSample {
            sent,
            received,
            server_received: answer.request_reception_time.ok_or_else(missing)?,
            server_sent: answer.response_transmission_time.ok_or_else(missing)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::LazyLock;

    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// A local instant with room on both sides, and what the server's clock shows at it.
    fn origin() -> (Instant, ServerTime) {
        static LOCAL: LazyLock<Instant> =
            LazyLock::new(|| Instant::now() + Duration::from_secs(3600));
        (*LOCAL, DateTime::from_timestamp(1_800_000_000, 0).unwrap())
    }

    /// An exchange starting `at` after the origin: `out` on the way there, `held` on the server,
    /// `back` on the way home. `skew` is how far the sample's idea of the server clock is off,
    /// for telling samples apart.
    fn sample(at: u64, out: u64, held: u64, back: u64, skew: i64) -> ClockSample {
        let (local, server) = origin();
        let server = server + TimeDelta::milliseconds(skew);
        ClockSample {
            sent: local + ms(at),
            received: local + ms(at + out + held + back),
            server_received: server + TimeDelta::milliseconds((at + out) as i64),
            server_sent: server + TimeDelta::milliseconds((at + out + held) as i64),
        }
    }

    #[test]
    fn nothing_is_known_before_the_first_sample() {
        let (local, server) = origin();
        let clock = ServerClock::new();
        assert_eq!(clock.to_server(local), None);
        assert_eq!(clock.to_local(server), None);
        assert_eq!(clock.round_trip(), None);
    }

    #[test]
    fn a_symmetric_exchange_gives_the_exact_offset() {
        let (local, server) = origin();
        let mut clock = ServerClock::new();
        clock.record(sample(0, 40, 10, 40, 0));

        // The server's 10 ms are not network time.
        assert_eq!(clock.round_trip(), Some(ms(80)));
        assert_eq!(clock.to_server(local), Some(server));
        assert_eq!(
            clock.to_server(local + ms(1500)),
            Some(server + TimeDelta::milliseconds(1500))
        );
        assert_eq!(
            clock.to_local(server + TimeDelta::seconds(2)),
            Some(local + ms(2000))
        );
        // Before the sample was taken, on both clocks.
        assert_eq!(
            clock.to_server(local - ms(250)),
            Some(server - TimeDelta::milliseconds(250))
        );
        assert_eq!(
            clock.to_local(server - TimeDelta::milliseconds(250)),
            Some(local - ms(250))
        );
    }

    #[test]
    fn a_lopsided_exchange_is_off_by_less_than_half_its_round_trip() {
        let (local, server) = origin();
        let mut clock = ServerClock::new();
        // 90 ms there, 10 ms back: the midpoint guess is 40 ms off.
        clock.record(sample(0, 90, 0, 10, 0));
        let error = clock.to_server(local).unwrap() - server;
        assert_eq!(error, TimeDelta::milliseconds(40));
        assert!(error.to_std().unwrap() <= clock.round_trip().unwrap() / 2);
    }

    #[test]
    fn the_sample_with_the_shortest_round_trip_is_used() {
        let (local, server) = origin();
        let mut clock = ServerClock::new();
        clock.record(sample(0, 200, 0, 200, 70));
        clock.record(sample(1000, 5, 0, 5, 0));
        clock.record(sample(2000, 100, 0, 100, -30));
        assert_eq!(clock.round_trip(), Some(ms(10)));
        assert_eq!(clock.to_server(local), Some(server));
    }

    #[test]
    fn old_samples_fall_out_so_a_drifting_clock_is_followed() {
        let (local, server) = origin();
        let mut clock = ServerClock::new();
        clock.record(sample(0, 1, 0, 1, 0));
        // The server's clock has since moved by 500 ms; these samples are slower but current.
        for round in 1..=ServerClock::SAMPLES_KEPT as u64 {
            clock.record(sample(round * 1000, 20, 0, 20, 500));
        }
        assert_eq!(clock.round_trip(), Some(ms(40)));
        assert_eq!(
            clock.to_server(local),
            Some(server + TimeDelta::milliseconds(500))
        );
    }
}
