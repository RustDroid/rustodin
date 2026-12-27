//! Notices a connection that keeps dropping.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// Counts unexpected disconnections. Restarts the user asked for are not
/// reported to it.
#[derive(Debug, Clone, Default)]
pub struct Stability {
    drops: VecDeque<Instant>,
}

impl Stability {
    const WINDOW: Duration = Duration::from_secs(60);
    const LIMIT: usize = 3;

    pub fn dropped(&mut self, now: Instant) {
        self.drops.push_back(now);
        self.forget(now);
    }

    /// True after three disconnections within a minute.
    pub fn is_unstable(&mut self, now: Instant) -> bool {
        self.forget(now);
        self.drops.len() >= Self::LIMIT
    }

    #[must_use]
    pub fn recent_drops(&self) -> usize {
        self.drops.len()
    }

    fn forget(&mut self, now: Instant) {
        while self
            .drops
            .front()
            .is_some_and(|at| now.duration_since(*at) > Self::WINDOW)
        {
            self.drops.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_drops_in_a_minute_are_too_many() {
        let start = Instant::now();
        let at = |seconds| start + Duration::from_secs(seconds);
        let mut stability = Stability::default();
        stability.dropped(at(0));
        stability.dropped(at(10));
        assert!(!stability.is_unstable(at(10)));
        stability.dropped(at(20));
        assert!(stability.is_unstable(at(20)));
        assert!(
            !stability.is_unstable(at(65)),
            "the first one is old by now"
        );
    }
}
