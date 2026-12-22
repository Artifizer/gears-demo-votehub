//! Waiting for what starts at the same time as the gear.

use std::fmt::Display;
use std::future::Future;
use std::time::Duration;

use async_trait::async_trait;
use toolkit::{Healthcheck, HealthcheckResult};

/// Attempts, half a second apart: a minute.
const ATTEMPTS: u32 = 120;
const RETRY: Duration = Duration::from_millis(500);

/// Calls `start` until it succeeds, for up to a minute: Event Broker may still be
/// starting when a gear registers its topics.
///
/// # Errors
/// The last failure.
pub async fn retry<T, F>(what: &str, start: impl Fn() -> F) -> anyhow::Result<T>
where
    F: Future<Output = anyhow::Result<T>>,
{
    for attempt in 1..ATTEMPTS {
        match start().await {
            Ok(started) => return Ok(started),
            Err(err) => log(what, attempt, &format!("{err:#}")),
        }
        tokio::time::sleep(RETRY).await;
    }
    start().await.map_err(|err| err.context(what.to_owned()))
}

/// Keeps `/readyz` at `503` until `started` holds. A gear's lifecycle state does not do
/// that: the gateway asks only the health checks that gears register.
pub struct StartupCheck<F> {
    name: &'static str,
    started: F,
}

impl<F: Fn() -> bool + Send + Sync + 'static> StartupCheck<F> {
    /// A check shown as `name` on `/health`.
    pub fn new(name: &'static str, started: F) -> Self {
        Self { name, started }
    }
}

#[async_trait]
impl<F: Fn() -> bool + Send + Sync + 'static> Healthcheck for StartupCheck<F> {
    fn name(&self) -> &'static str {
        self.name
    }

    async fn check(&self) -> HealthcheckResult {
        if (self.started)() {
            HealthcheckResult::healthy()
        } else {
            HealthcheckResult::unhealthy("still starting").with_code("starting")
        }
    }
}

fn log(what: &str, attempt: u32, error: &dyn Display) {
    tracing::debug!(what, attempt, error = %error, "not started yet");
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    use toolkit::{Healthcheck, HealthcheckStatus};

    #[tokio::test]
    async fn a_gear_is_unhealthy_until_it_has_started() {
        let started = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&started);
        let check = super::StartupCheck::new("outbox", move || seen.load(Ordering::Relaxed));
        assert_eq!(check.check().await.status, HealthcheckStatus::Unhealthy);
        started.store(true, Ordering::Relaxed);
        assert_eq!(check.check().await.status, HealthcheckStatus::Healthy);
    }

    #[tokio::test(start_paused = true)]
    async fn it_waits_and_gives_up_after_a_minute() {
        let calls = Cell::new(0);
        let third = super::retry("broker", || {
            calls.set(calls.get() + 1);
            let n = calls.get();
            async move {
                anyhow::ensure!(n == 3, "down");
                Ok(n)
            }
        });
        assert_eq!(third.await.unwrap(), 3);

        let never = super::retry("broker", || async { anyhow::bail!("down") });
        let err: anyhow::Result<()> = never.await;
        assert_eq!(format!("{:#}", err.unwrap_err()), "broker: down");
    }
}
