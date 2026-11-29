use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Exponential reconnect delays with +/-20% jitter, capped at `max`.
#[derive(Debug, Clone)]
pub struct Backoff {
    base: Duration,
    max: Duration,
    attempt: u32,
    rng: u64,
}

impl Backoff {
    pub fn new(base: Duration, max: Duration) -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15);
        Self::with_seed(base, max, seed)
    }

    /// Deterministic jitter, for tests.
    pub fn with_seed(base: Duration, max: Duration, seed: u64) -> Self {
        Self {
            base,
            max,
            attempt: 0,
            rng: seed | 1,
        }
    }

    /// Number of delays handed out since the last reset (1 after the first call).
    pub fn attempt(&self) -> u32 {
        self.attempt
    }

    pub fn reset(&mut self) {
        self.attempt = 0;
    }

    /// Delay before the next attempt: `base * 2^n`, jittered, never above `max`.
    pub fn next_delay(&mut self) -> Duration {
        let factor = 1u32 << self.attempt.min(16);
        let raw = self.base.saturating_mul(factor).min(self.max);
        self.attempt = self.attempt.saturating_add(1);
        // 0.8 ..= 1.2
        let jitter = 0.8 + (self.next_random() % 4001) as f64 / 10_000.0;
        raw.mul_f64(jitter).min(self.max)
    }

    // xorshift64
    fn next_random(&mut self) -> u64 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng = x;
        x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: Duration = Duration::from_millis(500);
    const MAX: Duration = Duration::from_secs(15);

    #[test]
    fn delays_grow_and_stay_within_jitter_bounds() {
        let mut backoff = Backoff::with_seed(BASE, MAX, 42);
        for n in 0..12u32 {
            let raw = BASE.saturating_mul(1u32 << n).min(MAX);
            let delay = backoff.next_delay();
            assert!(delay >= raw.mul_f64(0.79).min(MAX), "attempt {n}: {delay:?} too small");
            assert!(delay <= raw.mul_f64(1.21).min(MAX), "attempt {n}: {delay:?} too large");
        }
    }

    #[test]
    fn never_exceeds_the_cap() {
        let mut backoff = Backoff::with_seed(BASE, MAX, 7);
        for _ in 0..40 {
            assert!(backoff.next_delay() <= MAX);
        }
    }

    #[test]
    fn reset_starts_over() {
        let mut backoff = Backoff::with_seed(BASE, MAX, 1);
        for _ in 0..6 {
            backoff.next_delay();
        }
        assert_eq!(backoff.attempt(), 6);
        backoff.reset();
        assert_eq!(backoff.attempt(), 0);
        assert!(backoff.next_delay() <= BASE.mul_f64(1.21));
        assert_eq!(backoff.attempt(), 1);
    }
}
