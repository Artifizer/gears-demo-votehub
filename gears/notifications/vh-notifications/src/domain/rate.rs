//! The per-tenant limit on webhook requests (VH-INT-004), of this server.

use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::time::Instant;
use toolkit_macros::domain_model;
use uuid::Uuid;

/// A bucket per tenant that holds a minute's worth of requests and refills evenly.
#[domain_model]
pub struct RateLimit {
    per_minute: u32,
    buckets: Mutex<HashMap<Uuid, Bucket>>,
}

#[domain_model]
struct Bucket {
    left: f64,
    at: Instant,
}

impl RateLimit {
    /// At most `per_minute` requests per tenant.
    #[must_use]
    pub fn new(per_minute: u32) -> Self {
        Self {
            per_minute,
            buckets: Mutex::default(),
        }
    }

    /// Takes one request of the tenant.
    ///
    /// # Errors
    /// How long to wait for the next one.
    pub fn take(&self, tenant_id: Uuid) -> Result<(), Duration> {
        let now = Instant::now();
        let most = f64::from(self.per_minute);
        let per_second = most / 60.0;
        let mut buckets = self.buckets.lock().unwrap_or_else(PoisonError::into_inner);
        // A full bucket is as good as none.
        buckets.retain(|_, b| {
            b.left += now.duration_since(b.at).as_secs_f64() * per_second;
            b.at = now;
            b.left < most
        });
        let bucket = buckets.entry(tenant_id).or_insert(Bucket {
            left: most,
            at: now,
        });
        if bucket.left < 1.0 {
            return Err(Duration::from_secs_f64((1.0 - bucket.left) / per_second));
        }
        bucket.left -= 1.0;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use uuid::Uuid;

    use super::RateLimit;

    #[tokio::test(start_paused = true)]
    async fn one_tenant_does_not_use_up_another_ones_requests() {
        let limit = RateLimit::new(2);
        let [north, south] = [1, 2].map(Uuid::from_u128);
        assert!(limit.take(north).is_ok() && limit.take(north).is_ok());
        let wait = limit.take(north).unwrap_err();
        assert!(wait > Duration::from_secs(29) && wait <= Duration::from_secs(30));
        assert!(limit.take(south).is_ok());
        tokio::time::advance(Duration::from_secs(31)).await;
        assert!(limit.take(north).is_ok());
        assert!(limit.take(north).is_err());
    }
}
