//! Waiting for what starts at the same time as the gear.

use std::fmt::Display;
use std::future::Future;
use std::time::Duration;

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

fn log(what: &str, attempt: u32, error: &dyn Display) {
    tracing::debug!(what, attempt, error = %error, "not started yet");
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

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
