use std::time::SystemTime;

use crate::tracking::check_interval::CheckInterval;

/// When the next background check is due. Any check counts, also one that the user asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Schedule {
    interval: CheckInterval,
    /// The start of the latest check since the app started.
    last: Option<SystemTime>,
}

impl Schedule {
    #[must_use]
    pub fn new(interval: CheckInterval) -> Self {
        Self {
            interval,
            last: None,
        }
    }

    #[must_use]
    pub fn interval(&self) -> CheckInterval {
        self.interval
    }

    pub fn set_interval(&mut self, interval: CheckInterval) {
        self.interval = interval;
    }

    pub fn check_started(&mut self, at: SystemTime) {
        self.last = Some(at);
    }

    /// Stays due until a check starts, so one that had to wait for a run is made up for. It
    /// goes by the clock on the wall, which also counts while the computer sleeps.
    #[must_use]
    pub fn is_due(&self, now: SystemTime) -> bool {
        let Some(interval) = self.interval.duration() else {
            return false;
        };
        self.last.is_none_or(|last| {
            // An error means the clock was set back, so the time of the last check says nothing.
            now.duration_since(last)
                .map_or(true, |elapsed| elapsed >= interval)
        })
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn at(hours: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(hours * 60 * 60)
    }

    #[test]
    fn a_check_is_due_after_the_interval_until_one_starts() {
        let mut schedule = Schedule::new(CheckInterval::Daily);
        schedule.check_started(at(100));
        assert!(!schedule.is_due(at(123)));
        assert!(schedule.is_due(at(124)));
        assert!(schedule.is_due(at(130)));
        schedule.check_started(at(130));
        assert!(!schedule.is_due(at(131)));
    }

    #[test]
    fn a_new_interval_counts_from_the_same_check() {
        let mut schedule = Schedule::new(CheckInterval::Weekly);
        schedule.check_started(at(100));
        assert!(!schedule.is_due(at(107)));
        schedule.set_interval(CheckInterval::SixHours);
        assert!(schedule.is_due(at(107)));
        schedule.set_interval(CheckInterval::Off);
        assert!(!schedule.is_due(at(10_000)));
    }

    #[test]
    fn a_clock_that_was_set_back_makes_it_due() {
        let mut schedule = Schedule::default();
        schedule.check_started(at(100));
        assert!(schedule.is_due(at(50)));
    }
}
