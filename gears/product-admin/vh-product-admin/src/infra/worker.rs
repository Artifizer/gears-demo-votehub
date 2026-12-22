//! What runs next to the API: finishing changes that were interrupted.

use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use tokio_util::sync::CancellationToken;

use crate::domain::ProductAdminService;

/// Looks for changes without an outcome every `interval` until `cancel`. A change is
/// taken up when it is an interval old, so that one being made is left alone.
pub async fn reconcile(
    service: Arc<ProductAdminService>,
    interval: Duration,
    cancel: CancellationToken,
) {
    while cancel
        .run_until_cancelled(tokio::time::sleep(interval))
        .await
        .is_some()
    {
        let reconciled = service.reconcile(Utc::now() - interval);
        if let Some(Err(err)) = cancel.run_until_cancelled(reconciled).await {
            tracing::warn!(error = %err, "interrupted changes cannot be looked for");
        }
    }
}
