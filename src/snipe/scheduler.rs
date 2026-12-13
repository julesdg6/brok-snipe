use chrono::{DateTime, Utc};
use rand::Rng;

pub struct SchedulerConfig {
    pub mean_margin_ms: i64,
    pub stdev_margin_ms: i64,
    pub max_margin_ms: i64,
}

impl Default for SchedulerConfig {
    fn default() -> Self {
        SchedulerConfig {
            mean_margin_ms: 10_000,   // 10 seconds
            stdev_margin_ms: 2_000,   // 2 seconds
            max_margin_ms: 5_000,     // 5 seconds
        }
    }
}

pub struct Scheduler {
    config: SchedulerConfig,
}

impl Scheduler {
    pub fn new(config: SchedulerConfig) -> Self {
        Scheduler { config }
    }

    /// Calculate the snipe time for an auction ending at `end_time`.
    /// Returns None if the auction has already ended.
    /// If `hint_time` is provided, uses that instead of the gaussian calculation.
    pub fn snipe_time_for(&self, end_time: DateTime<Utc>, hint_time: Option<DateTime<Utc>>) -> Option<DateTime<Utc>> {
        let now = Utc::now();
        if now > end_time {
            return None;
        }

        let proposed_time = match hint_time {
            Some(t) => t,
            None => {
                // endTime - meanMargin + gaussian(stdev)
                let mut rng = rand::thread_rng();
                // Use Box-Muller for proper gaussian
                let u1: f64 = rng.gen();
                let u2: f64 = rng.gen();
                let z: f64 = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
                let offset_ms = (z * self.config.stdev_margin_ms as f64) as i64;

                end_time - chrono::Duration::milliseconds(self.config.mean_margin_ms)
                    + chrono::Duration::milliseconds(offset_ms)
            }
        };

        // Clamp to endTime - maxMargin
        let latest = end_time - chrono::Duration::milliseconds(self.config.max_margin_ms);
        Some(std::cmp::min(proposed_time, latest))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, Utc};

    #[test]
    fn test_snipe_time_for_future_auction() {
        let scheduler = Scheduler::new(SchedulerConfig::default());
        let end_time = Utc::now() + Duration::hours(1);
        let result = scheduler.snipe_time_for(end_time, None);
        assert!(result.is_some());
        let snipe_time = result.unwrap();
        // Should be before end_time - max_margin
        assert!(snipe_time <= end_time - Duration::milliseconds(5000));
    }

    #[test]
    fn test_snipe_time_for_ended_auction() {
        let scheduler = Scheduler::new(SchedulerConfig::default());
        let end_time = Utc::now() - Duration::hours(1);
        let result = scheduler.snipe_time_for(end_time, None);
        assert!(result.is_none());
    }

    #[test]
    fn test_snipe_time_with_hint() {
        let scheduler = Scheduler::new(SchedulerConfig::default());
        let end_time = Utc::now() + Duration::hours(1);
        let hint = Utc::now() + Duration::minutes(30);
        let result = scheduler.snipe_time_for(end_time, Some(hint));
        assert_eq!(result.unwrap(), hint);
    }
}