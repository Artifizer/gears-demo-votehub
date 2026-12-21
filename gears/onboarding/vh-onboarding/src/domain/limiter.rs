//! Rate limits of the anonymous sign-up routes (ADR-0018): fixed windows of one hour,
//! counted in memory. One process serves VoteHub (ADR-0015); several replicas would each
//! count on their own.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use toolkit_macros::domain_model;

const WINDOW: Duration = Duration::from_secs(3600);
/// Keys kept at once, so that a flood of addresses cannot grow the map without bound.
const MAX_KEYS: usize = 10_000;

/// Counts attempts per key.
#[domain_model]
pub struct RateLimiter {
    limit: u32,
    windows: Mutex<HashMap<String, (Instant, u32)>>,
}

impl RateLimiter {
    /// At most `limit` attempts per key and hour.
    #[must_use]
    pub fn new(limit: u32) -> Self {
        Self {
            limit,
            windows: Mutex::new(HashMap::new()),
        }
    }

    /// Counts one attempt of `key` at `now`; `false` when it is over the limit.
    pub fn admit(&self, key: &str, now: Instant) -> bool {
        let mut windows = self.windows.lock().unwrap_or_else(PoisonError::into_inner);
        if windows.len() >= MAX_KEYS {
            windows.retain(|_, (start, _)| now.duration_since(*start) < WINDOW);
        }
        if windows.len() >= MAX_KEYS && !windows.contains_key(key) {
            return false;
        }
        let (start, count) = windows.entry(key.to_owned()).or_insert((now, 0));
        if now.duration_since(*start) >= WINDOW {
            (*start, *count) = (now, 0);
        }
        if *count >= self.limit {
            return false;
        }
        *count += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{RateLimiter, WINDOW};
    use std::time::Instant;

    #[test]
    fn attempts_over_the_limit_wait_for_the_next_window() {
        let limiter = RateLimiter::new(2);
        let start = Instant::now();
        assert!(limiter.admit("a", start));
        assert!(limiter.admit("a", start));
        assert!(!limiter.admit("a", start));
        assert!(limiter.admit("b", start), "keys are counted apart");
        assert!(limiter.admit("a", start + WINDOW));
    }
}
