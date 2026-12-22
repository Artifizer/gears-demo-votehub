//! Configuration of the Notification Manager gear (`gears.notifications.config`).

use std::time::Duration;

use chrono::TimeDelta;
use serde::Deserialize;
use uuid::Uuid;

/// Notification Manager settings.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct NotificationsConfig {
    /// Root tenant, the home of the service identity.
    pub root_tenant_id: Uuid,
    /// The identity the gear consumes events, reads elections, results and addresses and
    /// keeps webhook secrets with; `access.bootstrap_assignments` gives it
    /// `notification_service` at the root tenant.
    pub service_subject_id: Uuid,
    /// Address of the web UI, for the links in mails.
    pub web_url: String,
    /// The mail relay; without one no mails are sent or recorded.
    pub mail: Option<MailConfig>,
    /// Voters are reminded so long before the voting ends.
    pub reminder_lead_hours: u32,
    /// Origins webhooks may use although they are not public HTTPS addresses, for example
    /// the receiver of the desktop launcher.
    pub trusted_origins: Vec<String>,
    /// Pauses between the attempts of a delivery; after the last one it has failed.
    pub retry_delays_secs: Vec<u32>,
    /// Webhook requests a tenant may cause per minute (VH-INT-004).
    pub deliveries_per_minute: u32,
}

/// An SMTP relay in the deployment's own network: it is spoken to without TLS or a login.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MailConfig {
    /// Host name of the relay.
    pub host: String,
    /// Port of the relay.
    pub port: u16,
    /// Sender address.
    pub from: String,
}

impl Default for NotificationsConfig {
    fn default() -> Self {
        Self {
            root_tenant_id: Uuid::nil(),
            service_subject_id: Uuid::nil(),
            web_url: "http://localhost:8078/".to_owned(),
            mail: None,
            reminder_lead_hours: 24,
            trusted_origins: Vec::new(),
            retry_delays_secs: vec![10, 60, 300, 1800, 7200],
            deliveries_per_minute: 60,
        }
    }
}

impl NotificationsConfig {
    /// Checks the settings the gear cannot run without.
    ///
    /// # Errors
    /// The first invalid setting.
    pub fn validate(&self) -> anyhow::Result<()> {
        anyhow::ensure!(
            !self.root_tenant_id.is_nil(),
            "notifications.root_tenant_id is required"
        );
        anyhow::ensure!(
            !self.service_subject_id.is_nil(),
            "notifications.service_subject_id is required"
        );
        anyhow::ensure!(
            self.deliveries_per_minute > 0,
            "notifications.deliveries_per_minute must be at least 1"
        );
        for origin in &self.trusted_origins {
            let url = url::Url::parse(origin)?;
            anyhow::ensure!(
                url.origin().ascii_serialization() == *origin,
                "notifications.trusted_origins: `{origin}` is not a scheme, host and port"
            );
        }
        if let Some(mail) = &self.mail {
            anyhow::ensure!(
                crate::domain::mail::is_address(&mail.from),
                "notifications.mail.from is not a mail address"
            );
        }
        Ok(())
    }

    /// See [`Self::reminder_lead_hours`].
    #[must_use]
    pub fn reminder_lead(&self) -> TimeDelta {
        TimeDelta::hours(i64::from(self.reminder_lead_hours))
    }

    /// See [`Self::retry_delays_secs`].
    #[must_use]
    pub fn retry_delays(&self) -> Vec<Duration> {
        let seconds = self.retry_delays_secs.iter();
        seconds
            .map(|s| Duration::from_secs(u64::from(*s)))
            .collect()
    }
}
