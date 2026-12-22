//! Back off and eventually stop after a port repeatedly fails just after opening.
use std::time::{Duration, Instant};

pub(crate) const RETRY_INTERVAL: Duration = Duration::from_secs(1);
const RAPID_LOSS_LIMIT: u8 = 5;

#[derive(Default)]
pub(crate) struct RetryBudget {
    opened_at: Option<Instant>,
    rapid_losses: u8,
}

impl RetryBudget {
    pub(crate) fn opened(&mut self, now: Instant) {
        self.opened_at = Some(now);
    }

    /// A connection change gives a previously failing device another chance.
    pub(crate) fn reset(&mut self) {
        self.rapid_losses = 0;
    }

    pub(crate) fn reopen_at(&mut self, now: Instant, normal_delay: Duration) -> Option<Instant> {
        let rapid = self
            .opened_at
            .take()
            .is_some_and(|opened| now.duration_since(opened) < RETRY_INTERVAL);
        if rapid {
            self.rapid_losses += 1;
            return (self.rapid_losses < RAPID_LOSS_LIMIT).then(|| now + RETRY_INTERVAL);
        }

        self.reset();
        Some(now + normal_delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapid_failures_wait_and_stop_until_a_connection_change() {
        let mut budget = RetryBudget::default();
        let mut now = Instant::now();
        for _ in 0..4 {
            budget.opened(now);
            assert_eq!(
                budget.reopen_at(now, Duration::ZERO),
                Some(now + Duration::from_secs(1))
            );
            now += Duration::from_secs(1);
        }
        budget.opened(now);
        assert_eq!(budget.reopen_at(now, Duration::ZERO), None);

        budget.reset();
        budget.opened(now);
        assert_eq!(
            budget.reopen_at(now, Duration::ZERO),
            Some(now + Duration::from_secs(1))
        );
    }

    #[test]
    fn a_stable_handle_recovers_at_the_normal_delay_and_restores_the_budget() {
        let mut budget = RetryBudget::default();
        let mut now = Instant::now();
        for _ in 0..4 {
            budget.opened(now);
            budget.reopen_at(now, RETRY_INTERVAL).unwrap();
            now += RETRY_INTERVAL;
        }

        budget.opened(now);
        now += Duration::from_secs(30);
        assert_eq!(
            budget.reopen_at(now, RETRY_INTERVAL),
            Some(now + RETRY_INTERVAL)
        );
        now += RETRY_INTERVAL;
        budget.opened(now);
        assert_eq!(
            budget.reopen_at(now, RETRY_INTERVAL),
            Some(now + RETRY_INTERVAL)
        );
    }
}
