//! Speed and remaining time.

use std::collections::VecDeque;
use std::time::Duration;

/// Averages the speed over the last few seconds, so that the estimate neither
/// jumps with every block nor lags behind a real change.
#[derive(Debug, Clone, Default)]
pub struct RateMeter {
    window: VecDeque<(Duration, u64)>,
    /// Bytes per second, about four times a second, for the graph.
    samples: Vec<(f32, f32)>,
}

impl RateMeter {
    const WINDOW: Duration = Duration::from_secs(5);
    const SAMPLE: f32 = 0.25;
    const MAX_SAMPLES: usize = 2400;

    pub fn update(&mut self, elapsed: Duration, done: u64) {
        self.window.push_back((elapsed, done));
        while self.window.len() > 2
            && self
                .window
                .front()
                .is_some_and(|(at, _)| elapsed.saturating_sub(*at) > Self::WINDOW)
        {
            self.window.pop_front();
        }
        let now = elapsed.as_secs_f32();
        if self
            .samples
            .last()
            .is_none_or(|(at, _)| now - at >= Self::SAMPLE)
            && let Some(speed) = self.bytes_per_second()
        {
            if self.samples.len() == Self::MAX_SAMPLES {
                // Halve the resolution instead of forgetting the beginning.
                let mut keep = false;
                self.samples.retain(|_| {
                    keep = !keep;
                    keep
                });
            }
            self.samples.push((now, speed as f32));
        }
    }

    #[must_use]
    pub fn bytes_per_second(&self) -> Option<f64> {
        let ((from, first), (to, last)) = (self.window.front()?, self.window.back()?);
        let seconds = to.saturating_sub(*from).as_secs_f64();
        (seconds > 0.05).then(|| last.saturating_sub(*first) as f64 / seconds)
    }

    #[must_use]
    pub fn remaining(&self, total: u64) -> Option<Duration> {
        let speed = self.bytes_per_second().filter(|s| *s >= 1.0)?;
        let (_, done) = self.window.back()?;
        Some(Duration::from_secs_f64(
            (total.saturating_sub(*done) as f64 / speed).min(359_999.0),
        ))
    }

    #[must_use]
    pub fn samples(&self) -> &[(f32, f32)] {
        &self.samples
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_steady_transfer_is_predicted_exactly() {
        let mut meter = RateMeter::default();
        for tick in 0..=100u64 {
            meter.update(Duration::from_millis(tick * 100), tick * 1_000_000);
        }
        assert!((meter.bytes_per_second().unwrap() - 10_000_000.0).abs() < 1.0);
        assert_eq!(meter.remaining(200_000_000), Some(Duration::from_secs(10)));
        assert!(meter.samples().len() > 30);
    }

    #[test]
    fn nothing_is_promised_without_data() {
        let mut meter = RateMeter::default();
        assert_eq!(meter.remaining(100), None);
        meter.update(Duration::ZERO, 0);
        assert_eq!(meter.remaining(100), None);
        meter.update(Duration::from_secs(9), 0);
        assert_eq!(
            meter.remaining(100),
            None,
            "a stalled transfer has no estimate"
        );
    }

    #[test]
    fn samples_are_bounded() {
        let mut meter = RateMeter::default();
        for tick in 0..10_000u64 {
            meter.update(Duration::from_millis(tick * 300), tick * 1000);
        }
        assert!(meter.samples().len() <= RateMeter::MAX_SAMPLES);
        assert!(meter.samples()[0].0 < 5.0, "the beginning is kept");
    }
}
